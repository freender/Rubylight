// The game on the Apple TV's Top Shelf, left for the extension in the folder both share
// (desktop/packaging/tvos/NightjarTopShelf.swift). tvOS lets an app write only to its caches there.
#import <Foundation/Foundation.h>
#import <TVServices/TVServices.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

static NSURL *nj_tv_top_shelf_folder(void) {
    // Whoever signs the app may rename it, and the group with it.
    NSString *app = NSBundle.mainBundle.bundleIdentifier;
    if (!app) {
        return nil;
    }
    NSURL *group = [NSFileManager.defaultManager
        containerURLForSecurityApplicationGroupIdentifier:[@"group." stringByAppendingString:app]];
    return [group URLByAppendingPathComponent:@"Library/Caches/TopShelf" isDirectory:YES];
}

// `game` is JSON of {"title", "link", "image"}, where "image" names the file `picture` is kept in.
// False when the signature came without the shared folder, or nothing could be written.
bool nj_tv_top_shelf_show(const char *game, const char *image, const uint8_t *picture, size_t len) {
    @autoreleasepool {
        NSURL *folder = nj_tv_top_shelf_folder();
        NSString *name = image ? [NSString stringWithUTF8String:image] : nil;
        if (!folder || !game || !name || !picture) {
            return false;
        }
        [NSFileManager.defaultManager createDirectoryAtURL:folder
                               withIntermediateDirectories:YES
                                                attributes:nil
                                                     error:NULL];
        NSData *art = [NSData dataWithBytes:picture length:len];
        NSData *json = [NSData dataWithBytes:game length:strlen(game)];
        if (![art writeToURL:[folder URLByAppendingPathComponent:name] atomically:YES] ||
            ![json writeToURL:[folder URLByAppendingPathComponent:@"game.json"] atomically:YES]) {
            return false;
        }
        [TVTopShelfContentProvider topShelfContentDidChange];
        return true;
    }
}

// Test only: when tvOS last asked the extension for the shelf.
size_t nj_tv_top_shelf_asked(char *buf, size_t cap) {
    @autoreleasepool {
        NSURL *file = [nj_tv_top_shelf_folder() URLByAppendingPathComponent:@"asked.txt"];
        NSString *asked = file ? [NSString stringWithContentsOfURL:file encoding:NSUTF8StringEncoding error:NULL] : nil;
        return asked ? strlcpy(buf, asked.UTF8String, cap) : 0;
    }
}
