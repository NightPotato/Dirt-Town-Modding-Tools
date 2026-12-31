//! Lets the Linux programs start on distributions older than the machine they are built on. glibc 2.43 gave `atan2f`, `asinf` and `acosf` new versions, and a
//! program linked there asks for those and will not start on anything older (Ubuntu 24.04 has 2.39, Debian 13 has 2.41). Defined here, they are the
//! program's own: worked out in double precision, whose functions kept their old versions.
#[no_mangle]
pub extern "C" fn atan2f(y: f32, x: f32) -> f32 { (y as f64).atan2(x as f64) as f32 }
#[no_mangle]
pub extern "C" fn asinf(x: f32) -> f32 { (x as f64).asin() as f32 }
#[no_mangle]
pub extern "C" fn acosf(x: f32) -> f32 { (x as f64).acos() as f32 }

#[cfg(test)]
mod tests {
    #[test] fn they_are_the_functions_they_stand_for() {
        use std::hint::black_box as b;
        assert_eq!(b(1.0f32).atan2(b(1.0)), std::f32::consts::FRAC_PI_4);
        assert_eq!(b(0.0f32).atan2(b(-1.0)), std::f32::consts::PI);
        assert_eq!(b(-0.0f32).atan2(b(-1.0)), -std::f32::consts::PI);
        assert_eq!(b(1.0f32).asin(), std::f32::consts::FRAC_PI_2);
        assert_eq!(b(-1.0f32).acos(), std::f32::consts::PI);
        assert!(b(2.0f32).asin().is_nan() && b(2.0f32).acos().is_nan() && b(f32::NAN).atan2(b(1.0)).is_nan());
    }
}
