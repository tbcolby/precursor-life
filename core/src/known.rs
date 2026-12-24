//! The library's machines, whichever way round and in whatever moment. Made by
//! `cargo test --release --test census -- --ignored the_table`, and checked by a test.

/// The two shapes of a glider.
pub const GLIDER: [u64; 2] = [1175300717046686247, 3265357349744970224];

/// What a shape has in common with itself later and turned round, and the number of the machine.
#[rustfmt::skip]
pub const KNOWN: [(u64, u16); 118] = [
    (0x104f81c66fd46227, 0), // Glider
    (0x0095ed32e112e11a, 1), // Lightweight spaceship
    (0x17a03286823279a3, 2), // Middleweight spaceship
    (0x2f878118f91541f0, 3), // Heavyweight spaceship
    (0x07ec5ae321d2f9a9, 4), // Sidecar
    (0x1c2d7520f099d94a, 5), // Hammerhead
    (0x003f73b01ff8e986, 6), // Coe ship
    (0x12c1df135b358ffd, 7), // Crab
    (0x0f736cc59f723eef, 8), // Canada goose
    (0x136187ad0f9d91c9, 9), // Dart
    (0x0a582a5aeac4a41f, 10), // Turtle
    (0x03fe3af43dc85d95, 11), // Spider
    (0x04a223a3f58dd29b, 12), // 56P6H1V0
    (0x0048a4b3a61f4870, 13), // Weekender
    (0x00eae4fd5f9e5abc, 14), // Loafer
    (0x0b2aa4885a061c52, 15), // Copperhead
    (0x01101c6251bf44e0, 16), // Gosper glider gun
    (0x0024b613d784fe4d, 17), // Simkin glider gun
    (0x9874add5079e2d37, 23), // Ten in a row
    (0x36ca40deaaec2775, 24), // Four in a T
    (0x96b1b7966b5bb295, 25), // Seven in a row
    (0x1c21cb23d355a4cf, 26), // Century
    (0x0327e95f4bc73a83, 27), // Herschel
    (0x49db4abee2377a85, 29), // B-heptomino
    (0x08099878b133574b, 30), // Pi-heptomino
    (0x0b49dd150311a260, 31), // Gliders by the dozen
    (0x2e2927df32ad1773, 32), // Queen bee
    (0x4c5d5dc5a15805aa, 33), // Thunderbird
    (0x14048f04e7bacb96, 34), // R-pentomino
    (0x0119ea0a6b8c86f5, 35), // Switch engine
    (0x2bc4d10a14e8d74e, 36), // Multum in parvo
    (0x05b79a2c115e848f, 37), // Acorn
    (0x28b639e03b24ff50, 38), // Rabbits
    (0x120444c6b8110456, 39), // Bunnies
    (0x20e435863330c77f, 42), // Blinker
    (0x1488561e35ea5cb5, 43), // Toad
    (0x5c4e926f0e0b2f5c, 44), // Beacon
    (0x00069b9d527a4c17, 45), // Clock
    (0x6b672287a84d2be8, 46), // Bipole
    (0x6b6e2fd4b9e771e7, 47), // Tripole
    (0x0c39683e6c0de52e, 48), // Quadpole
    (0x2fb90c128d44f2e0, 49), // Pentapole
    (0x419c88d5e67a26da, 50), // Hexapole
    (0x717bb44be854a256, 51), // Heptapole
    (0x3ca7b8885c9de1b4, 52), // Traffic light
    (0x3ade436126d3b2ee, 53), // Phoenix 1
    (0x226114f9c986970b, 54), // Pulsar
    (0x319aeae6f1c28c1a, 55), // Cross
    (0x02f0f56f23738a42, 56), // Caterer
    (0x5d574697b7bbb227, 57), // Nine pulsars
    (0x0cd7b0611183054f, 58), // Found here, period 3
    (0x001a4a14f3d87ef8, 59), // Mold
    (0x4adf70c6732faffd, 60), // Mazing
    (0x10f00ec264128e8b, 61), // Pinwheel
    (0x3af81ccb586a8d53, 62), // Octagon IV
    (0x47e42aff0014ef4c, 63), // Octagon 2
    (0x055d2efb7a8d9b88, 64), // Fumarole
    (0x187a1750a7fd7717, 65), // Found here, period 5
    (0x0e0d6a07bc8688cf, 66), // Unix
    (0x5237466ff9803549, 67), // A for all
    (0x01ac7b26e60b58c6, 68), // Rats
    (0x04a235b8e939d20a, 69), // Two blinkers and a pulsar
    (0x0a739e51e23e8031, 70), // Found here, period 6
    (0x065fa1960cd0b410, 71), // Burloaferimeter
    (0x11507489450ad7a0, 72), // Figure eight
    (0x13192dd37b0ae3b2, 73), // Kok's galaxy
    (0x008674cb0117edee, 74), // Blocker
    (0x0017c2f3d98971f7, 75), // Worker bee
    (0x06a15edd89cd6e83, 76), // Found here, period 10
    (0x431e059bc2f9f458, 77), // Another of period 10
    (0x05ef0e487dbeec5c, 78), // Tumbler
    (0x031c688c2b2cbe11, 79), // Two tumblers
    (0x023941454936dd0e, 80), // Pentadecathlon
    (0x05e79aeaddd13c21, 81), // Four pentadecathlons
    (0x16728da5e488c428, 82), // Achim's p16
    (0x08d2310a581f0ffc, 83), // Found here, period 20
    (0x02e42e237b4f6274, 84), // Queen bee shuttle
    (0x0a31a372fa26f4e7, 85), // Slow blinkers
    (0x05f090479b255787, 86), // Merzenich's p31
    (0x02352cadf927515a, 87), // Twin bees shuttle
    (0x006ce2bf120f8c5b, 87), // Twin bees shuttle
    (0x00f12afb8afe283a, 88), // Achim's p144
    (0xbd81eabcab6646b6, 104), // Block
    (0xf0df86d54aa1db44, 105), // Tub
    (0x1e9906705983b0fa, 106), // Boat
    (0x094a5d0bd8583476, 107), // Ship
    (0x1f87bbd3c9cf9d4f, 108), // Barge
    (0xa58df126cb601912, 109), // Beehive
    (0xbfe457b1ec1daae2, 110), // Aircraft carrier
    (0x3a954389df4990c7, 111), // Snake
    (0x3c1484a2318e5aa5, 112), // Loaf
    (0x3f3b19b9f4105011, 113), // Long boat
    (0x20503dcb6d6f10a0, 114), // Long snake
    (0x02b3deba8ebd24f7, 115), // Eater 1
    (0xf2b52811d85b191c, 116), // Pond
    (0x5ceccebc63aa9bf8, 117), // Mango
    (0x37b5896c3bc54c9d, 118), // Canoe
    (0x4af1197a94865984, 119), // Long ship
    (0x8bd1b996a6433290, 120), // Long barge
    (0x6046a7c1b6013494, 121), // Very long snake
    (0x02a3ca4c8cbb0b1b, 122), // Shillelagh
    (0x042a45e818e78ab3, 123), // Hook with tail
    (0x089f95e7acc78d2b, 124), // Tub with tail
    (0x2c7ec70189b0e3a4, 125), // Hat
    (0x08d2e5a1f46a894c, 126), // Integral sign
    (0x0db2a0e7318d2060, 127), // Very long ship
    (0x806f0cd812c35cf0, 128), // Bi-block
    (0xc696c3a786ed3427, 129), // Boat-tie
    (0x0695b203219fe7b4, 130), // Ship on boat
    (0xd096491a541d0722, 131), // Ship tie
    (0x0df7ae2a41825d70, 132), // Beehive with tail
    (0x2c9b6bc07bb8ddb6, 133), // Block on table
    (0x0d75566c7d8baf76, 134), // Table on table
    (0x12950190e23e54a3, 135), // Elevener
    (0x2bb7479f9f2f4651, 136), // Big S
    (0x2aa6ddb0e08377e5, 137), // Block and dock
    (0x20ca9bb487c1d71e, 138), // Moose antlers
    (0xc07bded2c459abbf, 139), // Honey farm
];
