import Foundation

struct APIError: LocalizedError {
    var message: String
    var status: Int?
    var errorDescription: String? { message }
}

/// Thin async client for the balatro-todo JSON API.
final class APIClient {
    var baseURL: String
    var key: String
    /// Talk to the demo table (/api/v1/demo): its own database, limitless money.
    var demo = false

    init(baseURL: String, key: String) {
        self.baseURL = baseURL
        self.key = key
    }

    private let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.keyDecodingStrategy = .convertFromSnakeCase
        return d
    }()

    private var root: String {
        var b = baseURL.trimmingCharacters(in: .whitespacesAndNewlines)
        while b.hasSuffix("/") { b.removeLast() }
        if !b.hasSuffix("/api/v1") { b += "/api/v1" }
        return demo ? b + "/demo" : b
    }

    func send<T: Decodable>(_ method: String, _ path: String, body: [String: Any]? = nil, as: T.Type = T.self) async throws -> T {
        let data = try await raw(method, path, body: body)
        do {
            return try decoder.decode(T.self, from: data)
        } catch {
            throw APIError(message: "Couldn't read the server's reply to \(path): \(error)")
        }
    }

    @discardableResult
    func call(_ method: String, _ path: String, body: [String: Any]? = nil) async throws -> Data {
        try await raw(method, path, body: body)
    }

    func get<T: Decodable>(_ path: String, as: T.Type = T.self) async throws -> T {
        try await send("GET", path, as: T.self)
    }

    private func raw(_ method: String, _ path: String, body: [String: Any]?) async throws -> Data {
        guard let url = URL(string: root + path) else { throw APIError(message: "Bad server address: \(baseURL)") }
        var req = URLRequest(url: url, timeoutInterval: 15)
        req.httpMethod = method
        req.setValue("Bearer \(key)", forHTTPHeaderField: "Authorization")
        req.setValue("application/json", forHTTPHeaderField: "Accept")
        if let body {
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.httpBody = try JSONSerialization.data(withJSONObject: body)
        } else if method != "GET" {
            req.setValue("application/json", forHTTPHeaderField: "Content-Type")
            req.httpBody = Data("{}".utf8)
        }
        let data: Data
        let resp: URLResponse
        do {
            (data, resp) = try await URLSession.shared.data(for: req)
        } catch {
            throw APIError(message: "Can't reach the server at \(baseURL). Is it running? (\(error.localizedDescription))")
        }
        let code = (resp as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(code) else {
            let msg = (try? JSONSerialization.jsonObject(with: data) as? [String: Any])?["error"] as? String
            throw APIError(message: msg ?? "Server returned \(code)", status: code)
        }
        return data
    }
}
