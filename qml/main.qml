import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15
import QtQuick.Window 2.15

// The Rust QObject is registered by cxx-qt-build via #[qml_element]
// in the module URI configured in build.rs (com.example.wgpu).
import com.example.wgpu 1.0

Window {
    id: root
    width: 1200
    height: 720
    visible: true
    color: "#141418"
    title: "Rust + CXX-Qt + wgpu - Demos"

    WgpuBridge {
        id: bridge
    }

    // Keep UI list in sync with src/demos.rs (simple static list for now).
    ListModel {
        id: demosModel
        ListElement { demoId: "triangle";    label: "RGB Triangle" }
        ListElement { demoId: "neon_circle"; label: "Neon Circle (SDF)" }
        ListElement { demoId: "gradient";    label: "Dark Gradient Quad" }
        ListElement { demoId: "checker";     label: "Checkerboard" }
        ListElement { demoId: "mandelbrot";  label: "Mandelbrot" }
    }

    RowLayout {
        anchors.fill: parent
        anchors.margins: 14
        spacing: 14

        // Left sidebar: demo picker
        Rectangle {
            Layout.preferredWidth: 280
            Layout.fillHeight: true
            radius: 8
            color: "#1a1d24"
            border.color: "#2a2f3a"
            border.width: 1

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 12
                spacing: 10

                Text {
                    text: "WGPU Demos"
                    color: "#f2f2f2"
                    font.pixelSize: 20
                    font.bold: true
                }

                Text {
                    text: "Pick a demo to render on the dark scene."
                    color: "#9aa2af"
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    color: "#12141a"
                    border.color: "#2a2f3a"
                    radius: 6
                    clip: true

                    ListView {
                        id: demoList
                        anchors.fill: parent
                        anchors.margins: 6
                        model: demosModel
                        spacing: 4
                        currentIndex: 0
                        clip: true

                        delegate: Rectangle {
                            required property int index
                            required property string demoId
                            required property string label
                            width: ListView.view.width
                            height: 40
                            radius: 5
                            color: ListView.isCurrentItem ? "#2a5bd7" : (mouse.containsMouse ? "#232833" : "transparent")
                            border.color: ListView.isCurrentItem ? "#5a8cff" : "transparent"

                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                anchors.left: parent.left
                                anchors.leftMargin: 10
                                anchors.right: parent.right
                                anchors.rightMargin: 10
                                text: label
                                color: ListView.isCurrentItem ? "#ffffff" : "#d7dbe3"
                                elide: Text.ElideRight
                                font.pixelSize: 13
                            }

                            MouseArea {
                                id: mouse
                                anchors.fill: parent
                                hoverEnabled: true
                                onClicked: {
                                    demoList.currentIndex = index
                                    bridge.render_demo(demoId)
                                }
                            }
                        }
                    }
                }

                Button {
                    Layout.fillWidth: true
                    text: "Render Selected"
                    onClicked: {
                        const item = demosModel.get(demoList.currentIndex)
                        if (item)
                            bridge.render_demo(item.demoId)
                    }
                }

                Button {
                    Layout.fillWidth: true
                    text: "Probe GPU"
                    onClicked: bridge.run_probe()
                }
            }
        }

        // Right side: render output
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: "Dark Scene Render"
                    color: "#f2f2f2"
                    font.pixelSize: 22
                    font.bold: true
                }
                Item { Layout.fillWidth: true }
                Text {
                    text: bridge.demo_id !== "" ? ("Demo: " + bridge.demo_id) : ""
                    color: "#9aa2af"
                    font.pixelSize: 12
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                color: "#0a0a10"          // dark scene backdrop
                border.color: "#2a2d36"
                border.width: 1
                radius: 8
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
                    text: bridge.image_url === "" ? "No frame yet - pick a demo from the left" : "Loading rendered frame..."
                }
            }

            Text {
                id: statusText
                text: bridge.status
                color: "#c9ced8"
                font.pixelSize: 12
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }
    }

    Component.onCompleted: {
        // Render initial demo (matches Rust default)
        const item = demosModel.get(demoList.currentIndex)
        if (item)
            bridge.render_demo(item.demoId)
        else
            bridge.render_current()
    }
}
