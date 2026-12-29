import QtQuick
import QtTest
import ".."

TestCase {
    name: "Main"
    when: windowShown
    visible: true
    width: 1404
    height: 1872

    Component {
        id: mainComponent

        Main {}
    }

    function test_main_has_what_appload_needs() {
        const item = createTemporaryObject(mainComponent, this);
        verify(item !== null, "Main.qml did not load");
        // AppLoad requires `signal close` and `function unloading()` on the root item.
        compare(typeof item.unloading, "function");
        compare(typeof item.close, "function"); // a signal is callable
        item.unloading();
        compare(item.width, 1404);
        compare(item.height, 1872);
    }
}
