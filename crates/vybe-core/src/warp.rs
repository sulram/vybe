//! WARP — where a picture's four corners land on an output, and the
//! homography that takes them there. Mathematics alone: it draws nothing and
//! reads no file. A calibration kept on disk is `vybe_io::keystone`.

/// Where the picture's four corners land on the output — a 4-corner keystone.
/// Exact for a flat face: the homography below is the whole correction, no
/// mesh needed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warp {
    /// TL, TR, BR, BL — each a fraction of the output, x rightward, **y
    /// downward** (the projector's own coordinates: this is the boundary, where
    /// pixels live). A corner may sit outside `0..1`.
    pub corners: [[f32; 2]; 4],
    /// Soft edge, as a fraction of the picture — lets neighbouring faces
    /// overlap without a seam. `0.0` = hard edge.
    pub feather: f32,
}

impl Default for Warp {
    /// At rest the picture is the whole output.
    fn default() -> Self {
        Self {
            corners: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            feather: 0.0,
        }
    }
}

impl Warp {
    /// A picture of one shape at rest in an output of another: contained,
    /// centered, undistorted — where a face sits before it is calibrated.
    /// (Sizes in any unit; only the two shapes matter.)
    pub fn fit(picture: [f32; 2], output: [f32; 2]) -> Self {
        let scale = (output[0] / picture[0]).min(output[1] / picture[1]);
        let half = [
            picture[0] * scale / output[0] * 0.5,
            picture[1] * scale / output[1] * 0.5,
        ];
        let (l, r, t, b) = (0.5 - half[0], 0.5 + half[0], 0.5 - half[1], 0.5 + half[1]);
        Self {
            corners: [[l, t], [r, t], [r, b], [l, b]],
            feather: 0.0,
        }
    }

    /// The homography taking the picture's uv (texel space: `(0,0)` top-left)
    /// to homogeneous clip space, as rows. Emitting its `w` from the vertex
    /// stage is what makes the GPU interpolate perspective-correctly.
    /// (Heckbert's unit-square-to-quad mapping.)
    pub fn rows(&self) -> [[f32; 4]; 3] {
        // Output fractions (y-down) -> clip space (y-up, -1..+1).
        let [p0, p1, p2, p3] = self.corners.map(|[x, y]| [2.0 * x - 1.0, 1.0 - 2.0 * y]);
        let (sx, sy) = (p0[0] - p1[0] + p2[0] - p3[0], p0[1] - p1[1] + p2[1] - p3[1]);
        let (dx1, dy1) = (p1[0] - p2[0], p1[1] - p2[1]);
        let (dx2, dy2) = (p3[0] - p2[0], p3[1] - p2[1]);
        let det = dx1 * dy2 - dy1 * dx2;
        // A parallelogram (or a degenerate quad) has no perspective term.
        let (g, h) = if det.abs() < 1e-9 {
            (0.0, 0.0)
        } else {
            ((sx * dy2 - sy * dx2) / det, (dx1 * sy - dy1 * sx) / det)
        };
        [
            [
                p1[0] - p0[0] + g * p1[0],
                p3[0] - p0[0] + h * p3[0],
                p0[0],
                0.0,
            ],
            [
                p1[1] - p0[1] + g * p1[1],
                p3[1] - p0[1] + h * p3[1],
                p0[1],
                0.0,
            ],
            [g, h, 1.0, 0.0],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(rows: [[f32; 4]; 3], u: f32, v: f32) -> [f32; 2] {
        let dot = |r: [f32; 4]| r[0] * u + r[1] * v + r[2];
        let w = dot(rows[2]);
        [dot(rows[0]) / w, dot(rows[1]) / w]
    }

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5
    }

    #[test]
    fn a_square_picture_rests_centered_in_a_wide_output() {
        let warp = Warp::fit([1200.0, 1200.0], [1920.0, 1200.0]);
        let inset = (1920.0 - 1200.0) / 2.0 / 1920.0;
        assert!(close(warp.corners[0], [inset, 0.0]));
        assert!(close(warp.corners[2], [1.0 - inset, 1.0]));
        // Same shape: the whole output.
        assert_eq!(Warp::fit([4.0, 3.0], [800.0, 600.0]), Warp::default());
    }

    #[test]
    fn warp_at_rest_is_the_whole_output() {
        let rows = Warp::default().rows();
        assert!(close(project(rows, 0.0, 0.0), [-1.0, 1.0])); // top-left
        assert!(close(project(rows, 1.0, 1.0), [1.0, -1.0])); // bottom-right
        assert!(close(project(rows, 0.5, 0.5), [0.0, 0.0]));
    }

    #[test]
    fn warp_lands_each_corner_where_it_was_pulled() {
        let warp = Warp {
            corners: [[0.1, 0.05], [0.9, 0.0], [1.0, 0.95], [-0.05, 1.0]],
            feather: 0.0,
        };
        let rows = warp.rows();
        let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        for (corner, [u, v]) in warp.corners.iter().zip(uv) {
            let clip = [2.0 * corner[0] - 1.0, 1.0 - 2.0 * corner[1]];
            assert!(close(project(rows, u, v), clip));
        }
    }
}
