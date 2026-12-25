import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15
import QtQuick.Window 2.15

// The Rust QObject is registered by cxx-qt-build via #[qml_element]
// in the module URI configured in build.rs (com.example.wgpu).
import com.example.wgpu 1.0

Window {
    id: root
    width: 1000
    height: 700
    visible: true
    color: "#141418"
    title: "Rust + CXX-Qt + wgpu - Triangle Demo"

    WgpuBridge {
        id: bridge
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 16
        spacing: 12

        Text {
            text: "CXX-Qt + wgpu"
            color: "#f2f2f2"
            font.pixelSize: 24
            font.bold: true
            Layout.alignment: Qt.AlignHCenter
        }

        Text {
            text: "Dark-scene triangle rendered by wgpu (offscreen) and displayed in QML."
            color: "#a8adb7"
            font.pixelSize: 13
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            color: "#0a0a10"          // dark scene backdrop
            border.color: "#2a2d36"
            border.width: 1
            radius: 6
            clip: true

            Image {
                id: renderImage
                anchors.fill: parent
                anchors.margins: 2
                fillMode: Image.PreserveAspectFit
                asynchronous: true
                cache: false
                source: bridge.image_url
                visible: status === Image.Ready
            }

            Text {
                anchors.centerIn: parent
                visible: renderImage.status !== Image.Ready
                color: "#7f8694"
                font.pixelSize: 14
                text: bridge.image_url === "" ? "No frame yet - click 'Render Triangle'" : "Loading rendered frame..."
            }
        }

        RowLayout {
            Layout.alignment: Qt.AlignHCenter
            spacing: 10

            Button {
                text: "Render Triangle"
                onClicked: bridge.render_triangle()
            }

            Button {
                text: "Probe GPU"
                onClicked: bridge.run_probe()
            }
        }

        Text {
            id: statusText
            text: bridge.status
            color: "#c9ced8"
            font.pixelSize: 12
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
        }
    }

    Component.onCompleted: {
        bridge.render_triangle()
    }
}
