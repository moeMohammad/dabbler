import DownloaderCore
import SwiftUI

struct SettingsView: View {
    @Bindable var store: DownloaderStore

    var body: some View {
        TabView(selection: $store.selectedSettingsTab) {
            GeneralSettingsTab(store: store)
                .tabItem {
                    Label("General", systemImage: "gearshape")
                }
                .tag(SettingsTab.general)

            ToolsSettingsTab(store: store)
                .tabItem {
                    Label("Tools", systemImage: "wrench.and.screwdriver")
                }
                .tag(SettingsTab.tools)
        }
        .frame(width: 540, height: 440)
    }
}

extension DownloaderStore {
    /// Binding that saves one setting through the core. `onChange` runs after each change made in the control.
    func settingBinding<Value>(
        _ keyPath: WritableKeyPath<AppSettingsDto, Value> & Sendable,
        onChange: @escaping @MainActor (Value) -> Void = { _ in }
    ) -> Binding<Value> {
        Binding(
            get: { self.settings[keyPath: keyPath] },
            set: { newValue in
                var updated = self.settings
                updated[keyPath: keyPath] = newValue
                self.updateSettings(updated)
                onChange(newValue)
            }
        )
    }
}
