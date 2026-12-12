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
        .frame(width: 540, height: 430)
    }
}
