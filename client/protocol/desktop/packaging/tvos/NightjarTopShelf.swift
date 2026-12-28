// The Apple TV's Top Shelf: the game Nightjar left in the folder it shares with this extension
// (ios_bridge/top_shelf.m). Without one tvOS shows the app's own picture.
import Foundation
import TVServices

@objc(NightjarTopShelf)
final class NightjarTopShelf: TVTopShelfContentProvider {
    private struct Game: Decodable {
        let title: String
        let link: URL
        let image: String
    }

    /// Whoever signs the app may rename it, and the group with it, so neither name is fixed here.
    private static var folder: URL? {
        guard let id = Bundle.main.bundleIdentifier, let end = id.lastIndex(of: ".") else { return nil }
        return FileManager.default
            .containerURL(forSecurityApplicationGroupIdentifier: "group." + id[..<end])?
            .appendingPathComponent("Library/Caches/TopShelf", isDirectory: true)
    }

    override func loadTopShelfContent(completionHandler: @escaping (TVTopShelfContent?) -> Void) {
        completionHandler(Self.content())
    }

    private static func content() -> TVTopShelfContent? {
        guard let folder else {
            NSLog("Nightjar Top Shelf: no shared folder")
            return nil
        }
        guard let data = try? Data(contentsOf: folder.appendingPathComponent("game.json")),
              let game = try? JSONDecoder().decode(Game.self, from: data)
        else { return nil }
        let item = TVTopShelfSectionedItem(identifier: game.link.absoluteString)
        item.title = game.title
        item.imageShape = .poster
        let image = folder.appendingPathComponent(game.image)
        item.setImageURL(image, for: .screenScale1x)
        item.setImageURL(image, for: .screenScale2x)
        item.displayAction = TVTopShelfAction(url: game.link)
        item.playAction = TVTopShelfAction(url: game.link)
        return TVTopShelfSectionedContent(sections: [TVTopShelfItemCollection(items: [item])])
    }
}
