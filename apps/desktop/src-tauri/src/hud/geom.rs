//! 变换与向量工具

pub type Mat4 = [[f32; 4]; 4];

pub fn identity() -> Mat4 {
    [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]
}

pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    for row in 0..4 {
        for col in 0..4 {
            out[row][col] = (0..4).map(|k| a[row][k] * b[k][col]).sum();
        }
    }
    out
}

pub fn translation(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = identity();
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}

pub fn scaling(x: f32, y: f32, z: f32) -> Mat4 {
    let mut m = identity();
    m[0][0] = x;
    m[1][1] = y;
    m[2][2] = z;
    m
}

pub fn rotation_xyz(deg_x: f32, deg_y: f32, deg_z: f32) -> Mat4 {
    // 与 JOML Quaternionf.rotationXYZ 一致：Rx * Ry * Rz
    let (x, y, z) = (deg_x.to_radians(), deg_y.to_radians(), deg_z.to_radians());
    let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
    let rx = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cx, -sx, 0.0],
        [0.0, sx, cx, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let ry = [
        [cy, 0.0, sy, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sy, 0.0, cy, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let rz = [
        [cz, -sz, 0.0, 0.0],
        [sz, cz, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    mul(&mul(&rx, &ry), &rz)
}

pub fn axis_rotation(axis: [f32; 3], degrees: f32) -> Mat4 {
    let angle = degrees.to_radians();
    let (s, c) = (angle.sin(), angle.cos());
    let [x, y, z] = axis;
    let t = 1.0 - c;
    [
        [t * x * x + c, t * x * y - s * z, t * x * z + s * y, 0.0],
        [t * x * y + s * z, t * y * y + c, t * y * z - s * x, 0.0],
        [t * x * z - s * y, t * y * z + s * x, t * z * z + c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

pub fn transform_point(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

pub fn normal_of(m: &Mat4, n: [f32; 3]) -> [f32; 3] {
    let r00 = m[1][1] * m[2][2] - m[1][2] * m[2][1];
    let r01 = m[1][0] * m[2][2] - m[1][2] * m[2][0];
    let r02 = m[1][0] * m[2][1] - m[1][1] * m[2][0];
    let det = m[0][0] * r00 - m[0][1] * r01 + m[0][2] * r02;
    if det.abs() < 1e-12 {
        return normalize([0.0, 1.0, 0.0]);
    }
    let inv = 1.0 / det;
    let i00 = r00 * inv;
    let i01 = -(m[0][1] * m[2][2] - m[0][2] * m[2][1]) * inv;
    let i02 = (m[0][1] * m[1][2] - m[0][2] * m[1][1]) * inv;
    let i10 = -r01 * inv;
    let i11 = (m[0][0] * m[2][2] - m[0][2] * m[2][0]) * inv;
    let i12 = -(m[0][0] * m[1][2] - m[0][2] * m[1][0]) * inv;
    let i20 = r02 * inv;
    let i21 = -(m[0][0] * m[2][1] - m[0][1] * m[2][0]) * inv;
    let i22 = (m[0][0] * m[1][1] - m[0][1] * m[1][0]) * inv;
    // 逆转置：N = (M^-1)^T * n
    normalize([
        i00 * n[0] + i10 * n[1] + i20 * n[2],
        i01 * n[0] + i11 * n[1] + i21 * n[2],
        i02 * n[0] + i12 * n[1] + i22 * n[2],
    ])
}

pub fn normalize(mut v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-9 {
        v[0] /= len;
        v[1] /= len;
        v[2] /= len;
    }
    v
}

pub fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[derive(Clone, Copy)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3::new(0.0, 0.0, 0.0);

    pub const fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z }
    }

    pub fn add(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub fn sub(self, other: Vec3) -> Vec3 {
        Vec3::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn scale(self, factor: f32) -> Vec3 {
        Vec3::new(self.x * factor, self.y * factor, self.z * factor)
    }

    pub fn dot(self, other: Vec3) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
}

#[derive(Clone, Copy)]
pub struct Mat3 {
    pub m: [f32; 9],
}

impl Mat3 {
    pub const fn identity() -> Mat3 {
        Mat3 { m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }
    }

    pub fn mul(self, other: Mat3) -> Mat3 {
        let a = self.m;
        let b = other.m;
        let mut m = [0.0f32; 9];
        for row in 0..3 {
            for column in 0..3 {
                m[row * 3 + column] = a[row * 3] * b[column]
                    + a[row * 3 + 1] * b[3 + column]
                    + a[row * 3 + 2] * b[6 + column];
            }
        }
        Mat3 { m }
    }

    pub fn apply(self, point: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0] * point.x + self.m[1] * point.y + self.m[2] * point.z,
            self.m[3] * point.x + self.m[4] * point.y + self.m[5] * point.z,
            self.m[6] * point.x + self.m[7] * point.y + self.m[8] * point.z,
        )
    }

    pub fn rotate_x(radians: f32) -> Mat3 {
        let (s, c) = radians.sin_cos();
        Mat3 { m: [1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c] }
    }

    pub fn rotate_y(radians: f32) -> Mat3 {
        let (s, c) = radians.sin_cos();
        Mat3 { m: [c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c] }
    }

    pub fn rotate_z(radians: f32) -> Mat3 {
        let (s, c) = radians.sin_cos();
        Mat3 { m: [c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0] }
    }

    pub fn scale(factor: f32) -> Mat3 {
        Mat3 { m: [factor, 0.0, 0.0, 0.0, factor, 0.0, 0.0, 0.0, factor] }
    }

    pub fn scale_xyz(x: f32, y: f32, z: f32) -> Mat3 {
        Mat3 { m: [x, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, z] }
    }

    pub fn flip_xy() -> Mat3 {
        Mat3 { m: [-1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0] }
    }
}

pub fn euler(x: f32, y: f32, z: f32) -> Mat3 {
    Mat3::rotate_z(z).mul(Mat3::rotate_y(y)).mul(Mat3::rotate_x(x))
}
