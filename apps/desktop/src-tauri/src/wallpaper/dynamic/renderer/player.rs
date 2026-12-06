use super::mapping::{source_rect_for, span_source};
use super::mf::{create_host, ensure_mf};
use super::*;

pub(super) struct Surface {
    pub(super) hwnd: HWND,
    swap: IDXGISwapChain1,
    video_device: ID3D11VideoDevice,
    video_context: ID3D11VideoContext,
    width: i32,
    height: i32,
}

struct Feed {
    reader: IMFSourceReader,
    enumerator: ID3D11VideoProcessorEnumerator,
    processor: ID3D11VideoProcessor,
    source: RECT,
    dest: RECT,
}

impl Feed {
    unsafe fn open(
        spec: &Spec,
        attributes: &IMFAttributes,
        surface: &Surface,
    ) -> Result<Feed, String> {
        unsafe {
            let (reader, frame_w, frame_h) = open_reader(&spec.video, attributes)?;
            let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
                InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
                InputFrameRate: DXGI_RATIONAL {
                    Numerator: 30,
                    Denominator: 1,
                },
                InputWidth: frame_w,
                InputHeight: frame_h,
                OutputFrameRate: DXGI_RATIONAL {
                    Numerator: 30,
                    Denominator: 1,
                },
                OutputWidth: surface.width as u32,
                OutputHeight: surface.height as u32,
                Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
            };
            let enumerator = surface
                .video_device
                .CreateVideoProcessorEnumerator(&content)
                .map_err(|_| "视频处理器创建失败".to_string())?;
            let processor = surface
                .video_device
                .CreateVideoProcessor(&enumerator, 0)
                .map_err(|_| "视频处理器初始化失败".to_string())?;
            let source = match &spec.span {
                Some(virtual_bounds) => span_source(
                    frame_w,
                    frame_h,
                    spec.bounds,
                    *virtual_bounds,
                    spec.transform,
                ),
                None => source_rect_for(
                    frame_w,
                    frame_h,
                    surface.width,
                    surface.height,
                    spec.transform,
                ),
            };
            Ok(Feed {
                reader,
                enumerator,
                processor,
                source,
                dest: RECT {
                    left: 0,
                    top: 0,
                    right: surface.width,
                    bottom: surface.height,
                },
            })
        }
    }
}

pub(super) struct Player {
    pub(super) surface: Surface,
    attributes: IMFAttributes,
    feed: Feed,
}

impl Player {
    pub(super) fn new(spec: &Spec) -> Result<Self, String> {
        // SAFETY: 全部接口由当前线程创建并在 Drop 中释放
        unsafe {
            ensure_mf();
            let hwnd = create_host(spec.bounds)?;
            let width = spec.bounds.width().max(1);
            let height = spec.bounds.height().max(1);

            let mut device: Option<ID3D11Device> = None;
            let mut context: Option<ID3D11DeviceContext> = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                Some(&[
                    D3D_FEATURE_LEVEL_11_0,
                    D3D_FEATURE_LEVEL_10_1,
                    D3D_FEATURE_LEVEL_10_0,
                ]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )
            .map_err(|_| "显卡初始化失败".to_string())?;
            let device = device.ok_or("显卡不可用")?;
            let context = context.ok_or("显卡上下文不可用")?;
            if let Ok(multithread) = device.cast::<ID3D10Multithread>() {
                let _ = multithread.SetMultithreadProtected(true);
            }

            let mut token = 0u32;
            let mut manager: Option<IMFDXGIDeviceManager> = None;
            MFCreateDXGIDeviceManager(&mut token, &mut manager)
                .map_err(|_| "媒体设备管理器创建失败".to_string())?;
            let manager = manager.ok_or("媒体设备管理器不可用")?;
            manager
                .ResetDevice(&device, token)
                .map_err(|_| "媒体设备绑定失败".to_string())?;

            let mut attributes: Option<IMFAttributes> = None;
            MFCreateAttributes(&mut attributes, 4).map_err(|_| "媒体属性创建失败".to_string())?;
            let attributes = attributes.ok_or("媒体属性不可用")?;
            let _ = attributes.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1);
            let _ = attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1);
            let _ = attributes.SetUINT32(&MF_LOW_LATENCY, 1);
            attributes
                .SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, &manager)
                .map_err(|_| "硬解上下文绑定失败".to_string())?;

            let factory: IDXGIFactory2 =
                CreateDXGIFactory1().map_err(|_| "显示工厂创建失败".to_string())?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width as u32,
                Height: height as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: BOOL(0),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                Flags: 0,
            };
            let swap = factory
                .CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)
                .map_err(|_| "壁纸画面创建失败".to_string())?;

            let video_device: ID3D11VideoDevice =
                device.cast().map_err(|_| "视频设备不可用".to_string())?;
            let video_context: ID3D11VideoContext =
                context.cast().map_err(|_| "视频上下文不可用".to_string())?;
            let surface = Surface {
                hwnd,
                swap,
                video_device,
                video_context,
                width,
                height,
            };
            let feed = Feed::open(spec, &attributes, &surface)?;
            Ok(Self {
                surface,
                attributes,
                feed,
            })
        }
    }

    /// 同一个窗口内换片源，窗口不重建
    fn switch(&mut self, spec: &Spec) -> Result<(), String> {
        let feed = unsafe { Feed::open(spec, &self.attributes, &self.surface) }?;
        self.feed = feed;
        Ok(())
    }

    pub(super) fn run(
        mut self,
        stop: &AtomicBool,
        paused: &AtomicBool,
        ready: mpsc::Sender<Result<(), String>>,
        commands: mpsc::Receiver<Command>,
    ) {
        let mut ready = Some(ready);
        let mut shown = false;
        let mut first_ts: Option<i64> = None;
        let mut started = Instant::now();
        let mut was_paused = false;

        while !stop.load(Ordering::Relaxed) {
            while let Ok(Command::Switch(spec, reply)) = commands.try_recv() {
                let result = self.switch(&spec);
                if result.is_ok() {
                    // 新片源时间轴从头开始，重置播放节奏避免加速
                    first_ts = None;
                    started = Instant::now();
                    was_paused = false;
                }
                let _ = reply.send(result);
            }
            if paused.load(Ordering::Relaxed) {
                was_paused = true;
                std::thread::sleep(Duration::from_millis(60));
                continue;
            }
            if was_paused {
                was_paused = false;
                first_ts = None;
                started = Instant::now();
            }

            // SAFETY: 读取与渲染都在当前线程完成
            let sample = unsafe {
                let mut actual = 0u32;
                let mut flags = 0u32;
                let mut timestamp = 0i64;
                let mut sample: Option<IMFSample> = None;
                if self
                    .feed
                    .reader
                    .ReadSample(
                        VIDEO_STREAM,
                        0,
                        Some(&mut actual),
                        Some(&mut flags),
                        Some(&mut timestamp),
                        Some(&mut sample),
                    )
                    .is_err()
                {
                    break;
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    let position = PROPVARIANT::from(0i64);
                    let _ = self
                        .feed
                        .reader
                        .SetCurrentPosition(&GUID::from_u128(0), &position);
                    first_ts = None;
                    started = Instant::now();
                    continue;
                }
                sample.map(|sample| (sample, timestamp))
            };

            let Some((sample, timestamp)) = sample else {
                continue;
            };
            let origin = *first_ts.get_or_insert(timestamp);
            let due = Duration::from_nanos(((timestamp - origin).max(0) as u64) * 100);
            let elapsed = started.elapsed();
            if due > elapsed {
                let wait = (due - elapsed).min(Duration::from_millis(200));
                std::thread::sleep(wait);
            }

            // SAFETY: 画面只在当前线程提交，接口引用在函数结束前释放
            unsafe {
                if self.present(&sample).is_err() {
                    break;
                }
                if !shown {
                    shown = true;
                    let _ = SetWindowPos(
                        self.surface.hwnd,
                        Some(HWND_TOP),
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                } else if let Some(notify) = ready.take() {
                    // 新窗口已合成后才允许关闭旧实例，跨模式切换也不会露底
                    let _ = DwmFlush();
                    let _ = notify.send(Ok(()));
                }
                let mut message = MSG::default();
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        }

        if let Some(notify) = ready.take() {
            let _ = notify.send(Err("视频未能出画".into()));
        }
        // SAFETY: 窗口与接口都在创建线程销毁
        unsafe {
            let _ = DestroyWindow(self.surface.hwnd);
        }
    }

    unsafe fn present(&mut self, sample: &IMFSample) -> windows::core::Result<()> {
        let input =
            unsafe { make_input_view(&self.surface.video_device, &self.feed.enumerator, sample) }?;
        let output = unsafe { self.output_view() }?;
        unsafe {
            self.surface
                .video_context
                .VideoProcessorSetStreamSourceRect(
                    &self.feed.processor,
                    0,
                    true,
                    Some(&self.feed.source),
                );
            self.surface.video_context.VideoProcessorSetStreamDestRect(
                &self.feed.processor,
                0,
                true,
                Some(&self.feed.dest),
            );
            let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: BOOL(1),
                OutputIndex: 0,
                InputFrameOrField: 0,
                PastFrames: 0,
                FutureFrames: 0,
                ppPastSurfaces: std::ptr::null_mut(),
                pInputSurface: std::mem::ManuallyDrop::new(Some(input)),
                ppFutureSurfaces: std::ptr::null_mut(),
                ppPastSurfacesRight: std::ptr::null_mut(),
                pInputSurfaceRight: std::mem::ManuallyDrop::new(None),
                ppFutureSurfacesRight: std::ptr::null_mut(),
            };
            let result = self.surface.video_context.VideoProcessorBlt(
                &self.feed.processor,
                &output,
                0,
                std::slice::from_ref(&stream),
            );
            std::mem::ManuallyDrop::drop(&mut stream.pInputSurface);
            std::mem::ManuallyDrop::drop(&mut stream.pInputSurfaceRight);
            result?;
            self.surface.swap.Present(0, DXGI_PRESENT(0)).ok()?;
        }
        Ok(())
    }

    unsafe fn output_view(&self) -> windows::core::Result<ID3D11VideoProcessorOutputView> {
        unsafe {
            let back_buffer: ID3D11Texture2D = self.surface.swap.GetBuffer::<ID3D11Texture2D>(0)?;
            let desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 {
                    Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 },
                },
            };
            let mut output: Option<ID3D11VideoProcessorOutputView> = None;
            self.surface.video_device.CreateVideoProcessorOutputView(
                &back_buffer,
                &self.feed.enumerator,
                &desc,
                Some(&mut output),
            )?;
            output.ok_or_else(windows::core::Error::from_thread)
        }
    }
}

/// 打开视频并协商成 NV12，返回源尺寸
unsafe fn open_reader(
    path: &std::path::Path,
    attributes: &IMFAttributes,
) -> Result<(IMFSourceReader, u32, u32), String> {
    unsafe {
        let path = HSTRING::from(path.to_string_lossy().as_ref());
        let reader = MFCreateSourceReaderFromURL(&path, attributes)
            .map_err(|_| "视频打开失败".to_string())?;
        reader.SetStreamSelection(ALL_STREAMS, false).ok();
        reader.SetStreamSelection(VIDEO_STREAM, true).ok();

        let native = reader
            .GetNativeMediaType(VIDEO_STREAM, 0)
            .map_err(|_| "视频没有可用画面".to_string())?;
        let size = native.GetUINT64(&MF_MT_FRAME_SIZE).unwrap_or(0);
        let frame_w = (size >> 32) as u32;
        let frame_h = size as u32;
        if frame_w == 0 || frame_h == 0 {
            return Err("视频尺寸无效".into());
        }
        let rate = native
            .GetUINT64(&MF_MT_FRAME_RATE)
            .unwrap_or((30u64 << 32) | 1);
        let aspect = native
            .GetUINT64(&MF_MT_PIXEL_ASPECT_RATIO)
            .unwrap_or((1u64 << 32) | 1);

        let media_type = MFCreateMediaType().map_err(|_| "视频格式创建失败".to_string())?;
        media_type
            .SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(|_| "视频格式设置失败".to_string())?;
        media_type
            .SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)
            .map_err(|_| "硬解格式设置失败".to_string())?;
        media_type
            .SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
            .ok();
        media_type.SetUINT64(&MF_MT_FRAME_SIZE, size).ok();
        media_type.SetUINT64(&MF_MT_FRAME_RATE, rate).ok();
        media_type.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, aspect).ok();
        reader
            .SetCurrentMediaType(VIDEO_STREAM, None, &media_type)
            .map_err(|_| "硬解输出格式不支持".to_string())?;
        Ok((reader, frame_w, frame_h))
    }
}

unsafe fn make_input_view(
    device: &ID3D11VideoDevice,
    enumerator: &ID3D11VideoProcessorEnumerator,
    sample: &IMFSample,
) -> windows::core::Result<ID3D11VideoProcessorInputView> {
    unsafe {
        let buffer = sample.GetBufferByIndex(0)?;
        let dxgi: IMFDXGIBuffer = buffer.cast()?;
        let mut resource: *mut std::ffi::c_void = std::ptr::null_mut();
        dxgi.GetResource(&ID3D11Texture2D::IID, &mut resource)?;
        if resource.is_null() {
            return Err(windows::core::Error::from_thread());
        }
        let texture = ID3D11Texture2D::from_raw(resource);
        let slice = dxgi.GetSubresourceIndex().unwrap_or(0);

        let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            FourCC: 0,
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_VPIV {
                    MipSlice: 0,
                    ArraySlice: slice,
                },
            },
        };
        let mut input: Option<ID3D11VideoProcessorInputView> = None;
        device.CreateVideoProcessorInputView(&texture, enumerator, &desc, Some(&mut input))?;
        input.ok_or_else(windows::core::Error::from_thread)
    }
}
