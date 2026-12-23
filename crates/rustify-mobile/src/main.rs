//! The phone interface in a window, to try it without a phone.
//! `rustify-mobile 360 740` opens it at another size.

fn main() -> Result<(), String> {
    let mut options = rustify_mobile::options();
    let size: Vec<f32> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    if let [w, h] = size[..] {
        options.size = (w, h);
    }
    rust_glass::run(options, rustify_mobile::Rustify::new())
}
