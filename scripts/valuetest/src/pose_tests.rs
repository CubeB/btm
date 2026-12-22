//! The maths of the pose against its plain form: the series of each whole angle.
use super::math::{series, to_x87, trig};

#[test]
fn every_angle_has_the_sine_and_cosine_of_its_series() {
    for angle in 1..=u16::MAX {
        let t = angle as i16 as i32;
        let [s, c] = series(t.abs());
        let got = trig(angle);
        let want = (to_x87(s.unsigned_abs(), (s < 0) != (t < 0)), to_x87(c.unsigned_abs(), c < 0));
        assert_eq!(((got.sm, got.se), (got.cm, got.ce)), want, "angle {angle}");
    }
}
