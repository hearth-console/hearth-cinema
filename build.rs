//! Builds the Qt side: the cxx and cxx-qt bridges, the C++ window with the
//! surface that libmpv draws on, and the `Hearth.Cinema` QML module.
//!
//! Qt is found through qmake: `QMAKE`, or `qmake6` or `qmake` on `PATH`; libmpv
//! through pkg-config.

use std::env;
use std::error::Error;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};
use hearth_linguist::Translation;
use winresource::WindowsResource;

fn main() -> Result<(), Box<dyn Error>> {
    forget_types_of_last_build()?;
    compile_translations()?;
    let module = QmlModule::new("Hearth.Cinema")
        .depend("QtQuick")
        .depend("QtQuick.Effects")
        .depend("QtQuick.Shapes")
        .depend("Hearth.Design")
        .depend("Hearth.Kit")
        .qml_files([
            "qml/Hearth/Cinema/Main.qml",
            "qml/Hearth/Cinema/BrowserView.qml",
            "qml/Hearth/Cinema/LinkView.qml",
            "qml/Hearth/Cinema/HomeView.qml",
            "qml/Hearth/Cinema/TitleView.qml",
            "qml/Hearth/Cinema/EpisodesView.qml",
            "qml/Hearth/Cinema/EpisodeCard.qml",
            "qml/Hearth/Cinema/EpisodePicture.qml",
            "qml/Hearth/Cinema/EpisodeRow.qml",
            "qml/Hearth/Cinema/DownloadButton.qml",
            "qml/Hearth/Cinema/RemovalDialog.qml",
            "qml/Hearth/Cinema/PlacesDialog.qml",
            "qml/Hearth/Cinema/DrivesDialog.qml",
            "qml/Hearth/Cinema/FurtherDialog.qml",
            "qml/Hearth/Cinema/OptionsDialog.qml",
            "qml/Hearth/Cinema/MarkingDialog.qml",
            "qml/Hearth/Cinema/Backdrop.qml",
            "qml/Hearth/Cinema/HomeMenu.qml",
            "qml/Hearth/Cinema/Avatar.qml",
            "qml/Hearth/Cinema/SettingsView.qml",
            "qml/Hearth/Cinema/SettingValues.qml",
            "qml/Hearth/Cinema/SettingWords.qml",
            "qml/Hearth/Cinema/SearchView.qml",
            "qml/Hearth/Cinema/GuideView.qml",
            "qml/Hearth/Cinema/GuideLine.qml",
            "qml/Hearth/Cinema/ProgrammeInfo.qml",
            "qml/Hearth/Cinema/DialRow.qml",
            "qml/Hearth/Cinema/WatchingNow.qml",
            "qml/Hearth/Cinema/ChannelCard.qml",
            "qml/Hearth/Cinema/Rows.qml",
            "qml/Hearth/Cinema/PosterCard.qml",
            "qml/Hearth/Cinema/PosterGrid.qml",
            "qml/Hearth/Cinema/Shade.qml",
            "qml/Hearth/Cinema/StartedCard.qml",
            "qml/Hearth/Cinema/Fading.qml",
            "qml/Hearth/Cinema/OfferView.qml",
            "qml/Hearth/Cinema/Passage.qml",
            "qml/Hearth/Cinema/Scene.qml",
            "qml/Hearth/Cinema/TitleAbout.qml",
            "qml/Hearth/Cinema/TitleInfo.qml",
            "qml/Hearth/Cinema/TitleName.qml",
            "qml/Hearth/Cinema/PlayerView.qml",
            "qml/Hearth/Cinema/Controls.qml",
            "qml/Hearth/Cinema/ActionButton.qml",
            "qml/Hearth/Cinema/TrackList.qml",
            "qml/Hearth/Cinema/TrackRow.qml",
            "qml/Hearth/Cinema/Hints.qml",
            "qml/Hearth/Cinema/SeekBar.qml",
            "qml/Hearth/Cinema/Thumbnail.qml",
            "qml/Hearth/Cinema/ThumbnailStrip.qml",
        ])
        .qml_file(QmlFile::from("qml/Hearth/Cinema/DownloadWords.qml").singleton(true))
        .qml_file(QmlFile::from("qml/Hearth/Cinema/WatchWords.qml").singleton(true));
    let system = env::var("CARGO_CFG_TARGET_OS")?;
    // It also tells the linker where libmpv is, which `libmpv2-sys` does not.
    let mpv = pkg_config::probe_library("mpv")?;
    let builder = CxxQtBuilder::new_qml_module(module);
    let builder = mpv
        .include_paths
        .iter()
        .fold(builder, CxxQtBuilder::include_dir);
    builder
        // Only the directory of the headers: cxx-qt-build watches it for changes, and
        // writes `.qmlls.ini` at the root, so the second build would start over.
        .crate_include_root(Some("cpp".to_owned()))
        .qt_module("Quick")
        .qt_module("OpenGL")
        .files([
            "src/bridge/browser.rs",
            "src/bridge/linker.rs",
            "src/bridge/player.rs",
            "src/bridge/window.rs",
        ])
        .cpp_file("cpp/window.h")
        .cpp_file("cpp/window.cpp")
        .cpp_file("cpp/redraw.h")
        .cpp_file("cpp/video_surface.h")
        .cpp_file("cpp/video_surface.cpp")
        .build();
    println!("cargo:rerun-if-changed=qml");
    if system == "windows" {
        // What Windows shows of the program.
        WindowsResource::new()
            .set_icon("packaging/windows/hearth-cinema.ico")
            .set("ProductName", "Hearth Cinema")
            .set("FileDescription", "Hearth Cinema")
            .compile_for("hearth-cinema")?;
    }
    Ok(())
}

/// Compiles the translations, and lists the languages of the interface for
/// `src/language.rs`, each with its translation and the names it has for all
/// the languages, from <https://github.com/unicode-org/cldr-json>.
fn compile_translations() -> Result<(), Box<dyn Error>> {
    let out = PathBuf::from(env::var("OUT_DIR")?);
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let list: String = hearth_linguist::compile(Path::new(""), &out)?
        .iter()
        .map(|Translation { locale, file }| {
            let names = root.join(format!("assets/cldr/{locale}.json"));
            format!(
                "Interface {{ language: {locale:?}, translation: include_bytes!({file:?}), \
                 names: include_bytes!({names:?}) }},\n"
            )
        })
        .collect();
    std::fs::write(
        out.join("interfaces.rs"),
        format!("static INTERFACES: &[Interface] = &[\n{list}];\n"),
    )?;
    Ok(())
}

/// Removes the description of the module's types that the last build left.
///
/// cxx-qt-build 0.10 runs `qmlcachegen` before it writes this file, so a later
/// build would compile the QML with the types of the build before.
fn forget_types_of_last_build() -> Result<(), Box<dyn Error>> {
    let modules = PathBuf::from(env::var("OUT_DIR")?).join("qt-build-utils/qml_modules");
    match std::fs::remove_file(modules.join("Hearth/Cinema/plugin.qmltypes")) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}
