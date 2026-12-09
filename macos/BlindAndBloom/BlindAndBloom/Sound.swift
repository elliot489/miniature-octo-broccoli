import AVFoundation

/// Neon Drive sound set (80s synthwave, see Sounds/). Every effect is a short bundled .m4a.
/// Jokers climb a pentatonic step each time one fires in a play, the Balatro way.
@MainActor
final class SoundBoard {
    static let shared = SoundBoard()

    var enabled: Bool {
        get { UserDefaults.standard.object(forKey: "sounds") as? Bool ?? true }
        set { UserDefaults.standard.set(newValue, forKey: "sounds") }
    }

    private var live: [(player: AVAudioPlayer, ends: Date)] = []

    /// Plays a bundled sound, optionally after a delay (seconds).
    func play(_ name: String, after delay: Double = 0, volume: Float = 0.8) {
        guard enabled, let url = Bundle.main.url(forResource: name, withExtension: "m4a"),
              let p = try? AVAudioPlayer(contentsOf: url) else { return }
        p.volume = volume
        p.prepareToPlay()
        if delay > 0 { p.play(atTime: p.deviceCurrentTime + delay) } else { p.play() }
        let now = Date()
        live.removeAll { $0.ends < now }
        live.append((p, now.addingTimeInterval(delay + p.duration + 0.5)))
    }

    /// When the first joker note lands, and the gap between notes. The score pop reveals each
    /// trace step on the same beat.
    static let firstStep = 0.32
    static let stepGap = 0.2

    func select() { play("sfx-select", volume: 0.5) }
    func draw() { play("sfx-draw", volume: 0.6) }

    /// One play (or several cards played together): the hit, each joker trigger a step higher,
    /// a riser when a blind streak of 3+ days is running, then the score.
    /// xMult triggers reuse the same rising notes, a touch louder.
    func playHand(jokerTriggers: Int, xMult: Set<Int> = [], streak: Int, blindBeaten: Bool) {
        play("sfx-play", volume: 0.7)
        var t = Self.firstStep
        for i in 0..<min(jokerTriggers, 12) {
            play("sfx-joker-\(i)", after: t, volume: xMult.contains(i) ? 0.95 : 0.7)
            t += Self.stepGap
        }
        if streak >= 3 {
            let level = streak >= 14 ? 5 : streak >= 10 ? 4 : streak >= 7 ? 3 : streak >= 5 ? 2 : 1
            play("sfx-streak-\(level)", after: t + 0.05, volume: 0.65)
            t += 0.6 + 0.12 * Double(level)
        }
        play("sfx-score", after: t + 0.05, volume: 0.6)
        if blindBeaten { play("sfx-blind", after: t + 0.7, volume: 0.75) }
    }
}
