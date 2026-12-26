import SwiftUI

/// The few places the Mac and iPhone apps differ inside shared code.
enum Platform {
    #if os(iOS)
    static let isPhone = true
    #else
    static let isPhone = false
    #endif

    /// The server listens on the Mac's localhost, which the Mac and the simulator can both reach.
    /// A real iPhone needs the address Tailscale gives the Mac, so it starts empty there.
    static let defaultServer: String = {
        #if os(iOS) && !targetEnvironment(simulator)
        return ""
        #else
        return "http://127.0.0.1:8787"
        #endif
    }()

    static let serverPrompt: Text? = isPhone ? Text("https://your-mac.your-tailnet.ts.net") : nil
}

extension View {
    @ViewBuilder func urlEntry() -> some View {
        #if os(iOS)
        keyboardType(.URL).textInputAutocapitalization(.never).autocorrectionDisabled()
        #else
        self
        #endif
    }

    @ViewBuilder func numberEntry() -> some View {
        #if os(iOS)
        keyboardType(.decimalPad)
        #else
        self
        #endif
    }

    /// Finger-sized target for the small "…" menus.
    @ViewBuilder func menuHitArea() -> some View {
        #if os(iOS)
        frame(width: 36, height: 32).contentShape(Rectangle())
        #else
        self
        #endif
    }
}
