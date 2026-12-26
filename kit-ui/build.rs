//! Builds the `Hearth.Kit` QML module with the C++ of the crate, and exports
//! them to the applications.
//!
//! Qt is found through qmake: `QMAKE`, or `qmake6` or `qmake` on `PATH`.

use std::env;
use std::error::Error;

use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() -> Result<(), Box<dyn Error>> {
    hearth_qt_build::forget_types_of_last_build("Hearth.Kit")?;
    hearth_qt_build::compile_translations()?;
    println!("cargo:rerun-if-changed=qml");
    let module = QmlModule::new("Hearth.Kit")
        .depend("QtQuick")
        .depend("QtQuick.Effects")
        .depend("Hearth.Design")
        .qml_file(QmlFile::from("qml/Hearth/Kit/KeyWords.qml").singleton(true))
        .qml_file(QmlFile::from("qml/Hearth/Kit/UpdateWords.qml").singleton(true))
        .qml_file("qml/Hearth/Kit/ActionDisc.qml")
        .qml_file("qml/Hearth/Kit/ActionPill.qml")
        .qml_file("qml/Hearth/Kit/ActionStack.qml")
        .qml_file("qml/Hearth/Kit/BackButton.qml")
        .qml_file("qml/Hearth/Kit/Bleed.qml")
        .qml_file("qml/Hearth/Kit/Card.qml")
        .qml_file("qml/Hearth/Kit/CardPicture.qml")
        .qml_file("qml/Hearth/Kit/CardRow.qml")
        .qml_file("qml/Hearth/Kit/CardWords.qml")
        .qml_file("qml/Hearth/Kit/Fading.qml")
        .qml_file("qml/Hearth/Kit/FocusList.qml")
        .qml_file("qml/Hearth/Kit/Glide.qml")
        .qml_file("qml/Hearth/Kit/LetterPad.qml")
        .qml_file("qml/Hearth/Kit/Menu.qml")
        .qml_file("qml/Hearth/Kit/MenuEntry.qml")
        .qml_file("qml/Hearth/Kit/MenuPage.qml")
        .qml_file("qml/Hearth/Kit/Navigation.qml")
        .qml_file("qml/Hearth/Kit/PageTitle.qml")
        .qml_file("qml/Hearth/Kit/Passage.qml")
        .qml_file("qml/Hearth/Kit/ProgressLine.qml")
        .qml_file("qml/Hearth/Kit/ProgressRing.qml")
        .qml_file("qml/Hearth/Kit/QuestionDialog.qml")
        .qml_file("qml/Hearth/Kit/QuitButton.qml")
        .qml_file("qml/Hearth/Kit/RowHeading.qml")
        .qml_file("qml/Hearth/Kit/Scene.qml")
        .qml_file("qml/Hearth/Kit/ServerList.qml")
        .qml_file("qml/Hearth/Kit/SettingRow.qml")
        .qml_file("qml/Hearth/Kit/Stretch.qml")
        .qml_file("qml/Hearth/Kit/SystemField.qml")
        .qml_file("qml/Hearth/Kit/Tap.qml")
        .qml_file("qml/Hearth/Kit/TopShade.qml")
        .qml_file("qml/Hearth/Kit/TypingView.qml")
        .qml_file("qml/Hearth/Kit/Waiting.qml")
        .qml_file("qml/Hearth/Kit/UpdateNotice.qml")
        .qml_file("qml/Hearth/Kit/UpdatesDialog.qml")
        .qml_file("qml/Hearth/Kit/WindowMetrics.qml");
    let builder = CxxQtBuilder::new_qml_module(module);
    let builder = match env::var("CARGO_CFG_TARGET_OS")?.as_str() {
        "android" => builder
            .file("src/android.rs")
            .cpp_file("cpp/awake_android.cpp")
            .cpp_file("cpp/drives_android.cpp")
            .cpp_file("cpp/stage_android.cpp")
            .cpp_file("cpp/updates_android.cpp"),
        "windows" => builder
            .cpp_file("cpp/awake_windows.cpp")
            .cpp_file("cpp/stage.cpp"),
        _ => builder
            .qt_module("DBus")
            .cpp_file("cpp/awake_linux.cpp")
            .cpp_file("cpp/stage.cpp"),
    };
    builder
        // Only the directory of the headers: cxx-qt-build watches it for changes, and
        // writes `.qmlls.ini` at the root, so the second build would start over.
        .crate_include_root(Some("cpp".to_owned()))
        .qt_module("Quick")
        .file("src/fling.rs")
        .file("src/icons.rs")
        .file("src/language.rs")
        .file("src/letter_pad.rs")
        .file("src/pictures.rs")
        .file("src/safe_area.rs")
        .file("src/touch.rs")
        .file("src/updates.rs")
        .cpp_file("cpp/awake.cpp")
        .cpp_file("cpp/language.cpp")
        .cpp_file("cpp/memory.cpp")
        .cpp_file("cpp/pictures.cpp")
        .cpp_file("cpp/touch.cpp")
        .build()
        .export_include_prefixes(["hearth-kit-ui"])
        .export();
    Ok(())
}
