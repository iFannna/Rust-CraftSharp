use super::*;

impl Screen {
    /// 玩家预览动画：`age` 为 20tps 游戏刻年龄，`swing` 为挥臂进度 0..1
    /// 关键姿势按 20tps 分布，挡位只决定中间帧密度，动作时长和轨迹不变
    pub fn animation(&self) -> crate::hud::player::Animation {
        let elapsed = self.elapsed_ms();
        crate::hud::player::Animation {
            age: elapsed as f32 / GAME_TICK_MS as f32,
            swing: self.swing.progress(self.now_ms),
            hurt: if self.now_ms < self.hurt_until { 1 } else { 0 },
        }
    }

    /// 血量下降时让玩家预览红闪
    pub fn set_hurt(&mut self, until_ms: u64) {
        self.hurt_until = until_ms;
    }

    /// 输入事件先同步时钟，丢弃与双击等计时不落后于最近的帧
    pub fn set_now(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
    }

    fn elapsed_ms(&self) -> u64 {
        self.now_ms
            .saturating_sub(self.origin_ms.unwrap_or(self.now_ms))
    }

    pub(crate) fn start_swing(&mut self) {
        self.swing.trigger(self.now_ms);
    }

    pub fn set_cursor(&mut self, position: (f32, f32)) {
        self.cursor = position;
    }

    /// 当前正在拖拽分配的格子，按进入顺序
    pub fn drag_slots(&self) -> &[Slot] {
        self.drag
            .as_ref()
            .map(|drag| drag.slots.as_slice())
            .unwrap_or(&[])
    }

    /// 取出只影响个别格子的待重绘请求
    pub fn take_damage_slots(&mut self) -> Vec<Slot> {
        std::mem::take(&mut self.damage_slots)
    }

    pub(super) fn on_tick(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
        if self.origin_ms.is_none() {
            self.origin_ms = Some(now_ms);
        }
        let blink = self.cursor_blink();
        if self.search.focused && blink != self.last_blink {
            self.redraw = true;
        }
        self.last_blink = blink;
        if self.any_glint() {
            let frame = icons::glint_frame();
            if frame != self.last_glint_frame {
                self.animated = true;
            }
            self.last_glint_frame = frame;
        }
        let dynamic = self.dynamic_signature();
        if dynamic != self.last_dynamic {
            self.animated = true;
            self.last_dynamic = dynamic;
        }
        self.swing.advance(now_ms);
    }

    fn any_glint(&self) -> bool {
        self.visible_stacks()
            .any(|stack| data::get().stacks[stack.def as usize].glint)
    }

    /// 可见物品中所有随帧变化图标的状态签名；变化时重绘。
    fn dynamic_signature(&self) -> u64 {
        let mut hash = 0xcbf29ce484222325u64;
        for stack in self.visible_stacks() {
            if let Some(token) = icons::dynamic_token(stack.def) {
                hash ^= ((stack.def as u64) << 32) | (token & 0xffff_ffff);
                hash = hash.wrapping_mul(0x100000001b3);
            }
        }
        hash
    }

    /// 当前屏幕上所有会绘制的物品：标签图标、可见创造格、物品栏页物品、手持物。
    fn visible_stacks(&self) -> impl Iterator<Item = ItemStack> + '_ {
        let tabs = data::get().tabs.iter().map(|tab| ItemStack::one(tab.icon));
        let start = if self.is_inventory() {
            0
        } else {
            self.row_index() * self.columns()
        };
        let cells = self
            .items
            .iter()
            .skip(start)
            .take(GRID_ROWS as usize * self.columns())
            .flatten()
            .cloned();
        let inventory: Vec<ItemStack> = if self.is_inventory() {
            self.menu
                .inventory
                .slots()
                .filter_map(|slot| self.menu.inventory.stack(slot))
                .collect()
        } else {
            Vec::new()
        };
        tabs.chain(cells).chain(inventory).chain(self.menu.carried_item())
    }

    /// 当前悬停物应显示的 tooltip 行；`None` 表示隐藏。
    pub fn tooltip(&self) -> Option<Vec<Vec<Run>>> {
        if let Some(tab) = self.hover_tab {
            let title = data::get().tabs[tab].title[self.lang].clone();
            return Some(vec![vec![Run {
                text: title,
                color: 0xFFFFFF,
                flags: 0,
            }]]);
        }
        let slot = self.hover?;
        if slot == Slot::Trash {
            let text = data::get().bin_slot[self.lang].clone();
            return Some(vec![vec![Run {
                text,
                color: 0xFFFFFF,
                flags: 0,
            }]]);
        }
        if self.menu.carried.is_some() {
            return None;
        }
        let stack = self.slot_stack(slot)?;
        let data = data::get();
        let mut lines = data.hover_tooltip(stack.def as usize, self.lang, self.advanced);
        if lines.is_empty() {
            return None;
        }
        if let Some(line) = lines.first_mut() {
            let color = crate::hud::item::item_name_color(stack.def, self.lang, &stack.enchantments);
            for run in line {
                run.color = color;
            }
        }
        if !stack.enchantments.is_empty()
            && crate::hud::item::item_ref(stack.def).0 == "minecraft:enchanted_book"
        {
            // 附魔书按具体词条重建提示行，丢弃创造数据里烘焙的单条词条行
            lines.truncate(1);
            lines.splice(1..1, enchant_lines(&stack.enchantments, self.lang));
        }
        let creative_slot = matches!(slot, Slot::Creative(_));
        if !(self.kind() == Kind::Category && creative_slot) {
            if self.kind() == Kind::Search && creative_slot {
                for tag in &self.visible_tags {
                    if data.stacks[stack.def as usize].tags.contains(tag) {
                        let name = format!("#{}", data.tags[*tag as usize]);
                        lines.insert(
                            1,
                            vec![Run {
                                text: name,
                                color: COLOR_DARK_PURPLE,
                                flags: 0,
                            }],
                        );
                    }
                }
            }
            for (at, tab_index) in (1usize..).zip(data.tabs_of_stack[stack.def as usize].iter()) {
                let title = data.tabs[*tab_index as usize].title[self.lang].clone();
                lines.insert(
                    at,
                    vec![Run {
                        text: title,
                        color: COLOR_BLUE,
                        flags: 0,
                    }],
                );
            }
        }
        Some(lines)
    }

    pub fn cursor_blink(&self) -> bool {
        self.now_ms / CURSOR_BLINK_MS % 2 == 0
    }
}

fn enchant_lines(list: &[crate::slots::Enchantment], lang: usize) -> Vec<Vec<Run>> {
    let data = crate::hud::inventory::enchant::data::get();
    list.iter()
        .map(|entry| {
            let text = data
                .index(&entry.id)
                .map(|index| {
                    crate::hud::inventory::enchant::names::fullname(index, entry.level as i32, lang)
                })
                .unwrap_or_else(|| entry.id.clone());
            vec![Run {
                text,
                color: 0xAAAAAA,
                flags: 0,
            }]
        })
        .collect()
}
