import QtQuick
import QtTest
import ".."

TestCase {
    name: "Main"
    when: windowShown

    Component {
        id: mainComponent

        Main {
            width: 100
            height: 100
        }
    }

    function test_main_loads() {
        const item = createTemporaryObject(mainComponent, this);
        verify(item !== null, "Main.qml did not load");
        compare(typeof item.unloading, "function");
    }
}
