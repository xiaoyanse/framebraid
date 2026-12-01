#[path = "../sdk-support/build-support/version_info.rs"]
mod version_info;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    version_info::embed(&version_info::Fields {
        file_description: "FrameBraid Vision SDK",
        internal_name: "am_vision",
        original_filename: "am_vision.dll",
    })
}
