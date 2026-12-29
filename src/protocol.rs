/// Default Minecraft Java Edition protocol version (1.21.8 = 772).
///
/// NOTE: Minecraft 26.4 / 26.4.1 use protocol versions 778 / 779.
/// Because exact clientbound/serverbound packet ID tables for 26.4/26.4.1
/// could not be verified automatically against a live generator, this module
/// keeps the verified 1.21.8 (772) packet IDs from this repository and
/// centralizes every ID here so updating to 778/779 (e.g. from Mojang's
/// `packets.json` report or `PrismarineJS/minecraft-data`) is a single-file edit.
/// You can also override the handshake protocol version at runtime with
/// `--protocol <version>`.
pub const DEFAULT_PROTOCOL_VERSION: u32 = 772;

/// Handshake next_state / intent values.
pub mod intent {
    pub const STATUS: u32 = 1;
    pub const LOGIN: u32 = 2;
}

/// Packet IDs for the Status state.
pub mod status {
    pub mod c2s {
        pub const STATUS_REQUEST: u32 = 0x00;
        pub const PING_REQUEST: u32 = 0x01;
    }

    pub mod s2c {
        pub const STATUS_RESPONSE: u32 = 0x00;
        pub const PONG_RESPONSE: u32 = 0x01;
    }
}

/// Packet IDs for the Handshaking / Login state.
pub mod login {
    pub mod c2s {
        pub const HANDSHAKE: u32 = 0x00;
        pub const LOGIN_START: u32 = 0x00;
        pub const LOGIN_PLUGIN_RESPONSE: u32 = 0x02;
        pub const LOGIN_ACKNOWLEDGED: u32 = 0x03;
        pub const COOKIE_RESPONSE: u32 = 0x04;
    }

    pub mod s2c {
        pub const DISCONNECT: u32 = 0x00;
        pub const ENCRYPTION_REQUEST: u32 = 0x01;
        pub const LOGIN_SUCCESS: u32 = 0x02;
        pub const SET_COMPRESSION: u32 = 0x03;
        pub const LOGIN_PLUGIN_REQUEST: u32 = 0x04;
        pub const COOKIE_REQUEST: u32 = 0x05;
    }
}

/// Packet IDs for the Configuration state.
pub mod config {
    pub mod c2s {
        pub const CLIENT_INFORMATION: u32 = 0x00;
        pub const COOKIE_RESPONSE: u32 = 0x01;
        pub const FINISH_CONFIGURATION: u32 = 0x03;
        pub const KEEP_ALIVE: u32 = 0x04;
        pub const PONG: u32 = 0x05;
        pub const RESOURCE_PACK_RESPONSE: u32 = 0x06;
        pub const SELECT_KNOWN_PACKS: u32 = 0x07;
    }

    pub mod s2c {
        pub const COOKIE_REQUEST: u32 = 0x00;
        pub const DISCONNECT: u32 = 0x02;
        pub const FINISH_CONFIGURATION: u32 = 0x03;
        pub const KEEP_ALIVE: u32 = 0x04;
        pub const PING: u32 = 0x05;
        pub const ADD_RESOURCE_PACK: u32 = 0x09;
        pub const TRANSFER: u32 = 0x0B;
        pub const SELECT_KNOWN_PACKS: u32 = 0x0E;
    }
}

/// Packet IDs for the Play state.
pub mod play {
    pub mod c2s {
        pub const CONFIRM_TELEPORTATION: u32 = 0x00;
        pub const CHAT_MESSAGE: u32 = 0x08;
        pub const KEEP_ALIVE: u32 = 0x1B;
        pub const SET_PLAYER_POSITION_AND_ROTATION: u32 = 0x1E;
        pub const PLAYER_COMMAND: u32 = 0x29;
        pub const SET_HELD_ITEM: u32 = 0x34;
        pub const SWING_ARM: u32 = 0x3C;
    }

    pub mod s2c {
        pub const COOKIE_REQUEST: u32 = 0x15;
        pub const DISCONNECT: u32 = 0x1C;
        pub const KEEP_ALIVE: u32 = 0x26;
        pub const LOGIN: u32 = 0x2B;
        pub const SYNCHRONIZE_PLAYER_POSITION: u32 = 0x41;
        pub const TRANSFER: u32 = 0x7A;
    }
}
