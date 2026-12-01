#[path = "../sdk-support/build-support/version_info.rs"]
mod version_info;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    version_info::embed(&version_info::Fields {
        file_description: "FrameBraid Media SDK",
        internal_name: "am_camera",
        original_filename: "am_camera.dll",
    })
}
