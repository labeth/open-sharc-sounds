# Studio protocol (OHEP v1)

<!-- ENGMODEL-OWNER-UNIT: FU-SND-PACK -->
<!-- TRLC-LINKS: REQ-SND-040 -->
<!-- ENGMODEL-LINKS: IF-SND-EDITOR-PROTOCOL -->

The protocol between Sound Studio (`open-sound-studio`) and a unit that runs our own firmware, the
simulator, or the studio's trial unit. It is our own design: request/response frames with a
CRC, carried over two transports. Nothing here follows a vendor protocol.

This file describes the frames and how they travel. The messages are described where the device
implements them: `docs/editor-protocol-impl.md` in open-helixlt-firmware (code:
`host/crates/ohfw-app/src/editor/`). The studio's side lives in `open-sound-studio`
(`src/lib/client.ts`); its trial unit (`src/lib/mockunit.ts`) answers the same messages in the page.

## 1. Frame

All integers little-endian.

```
offset size
0      2    magic     0x4F 0x48 ("OH")
2      1    version   1
3      1    flags     bit 0 response, bit 1 error, bit 2 event (unsolicited), others 0
4      2    type      message type
6      2    reserved  0
8      4    seq       request sequence number, echoed in the response; 0 in events
12     4    length    payload bytes, <= max frame - 20
16     n    payload
16+n   4    CRC-32    zlib CRC over bytes 0 .. 16+n-1
```

- A receiver drops a frame with a bad magic, version or CRC and answers nothing to it; the host
  reports that the unit did not answer in time.
- `max frame` is exchanged in HELLO; both sides start with 4096 bytes. The device firmware
  should offer at least 16 384 (an upload chunk of 16 KiB plus header).
- The host sends one request at a time per transport, UPLOAD_DATA too. The device answers a request that
  comes before the last answer with the error `BUSY`.
- Timeouts: 2 s per request on hardware; the simulator runs about 0.07× real time, so clients
  connected to it (§2.2) use 60 s.

Payload encoding: fields in order, `u8/u16/u32/f32` little-endian, `str` = `u16 length` + UTF-8,
`bytes` = `u32 length` + data, `id` = 16 raw bytes (item id, `docs/formats.md` §6),
`list<T>` = `u16 count` + T…

## 2. Transports

### 2.1 USB vendor interface (WebUSB)

The firmware adds one vendor-specific interface to its configuration: class `0xFF`, subclass
`0x48`, protocol `0x01`, with two bulk endpoints, max packet 512 (high speed) / 64 (full speed).
Hosts find it **by this class triple, never by interface or endpoint number** (the studio's
WebUSB filter and the bridge both do). The layout of the device firmware: IF0
audio control, IF1/IF2 audio streaming, IF3 MIDI, IF4 studio with EP OUT `0x05` / IN `0x85`.
The device presents its own USB ids (pid.codes test id `1209:0001` until a product id is
registered), never the original product's ids, so no other host software mistakes it for the
original unit. A WebUSB platform capability descriptor (BOS) and Microsoft OS 2.0 descriptors
(compatible id `WINUSB`) make the interface claimable from Chrome on Linux, macOS and Windows
without a driver.

One frame per transfer in each direction: the sender writes the whole frame; a frame whose
length is a multiple of the max packet size ends with a zero-length packet. The receiver
reads with a buffer of `max frame` bytes. Vendor control requests are not used.

### 2.2 WebSocket (simulator bridge, tests)

`ws://host:port/ohep`, binary messages, one frame per message. The bridge (`bridge/` in `open-sound-studio`) is a USB/IP
client of the simulator (`helixlt-sim run --usbip ADDR`) that claims the vendor interface of §2.1 and forwards each transfer as one WebSocket message, so the
simulated firmware sees exactly the USB traffic a browser would cause.

A browser lets any page open a WebSocket to the computer it runs on, and names the page's origin. The bridge
takes pages of this computer (`localhost`, `127.0.0.1`, `[::1]`), the native app and programs that name no
origin; it answers all others with 403. `--origin https://studio.example` lets one more in.

## 3. What the question before a new sound guards against

A sound waits on the unit until the player has said yes to that one file. The studio sends the yes itself for
sounds that it built from its library or from the player's own source, and otherwise asks first
([sound-modules.md](sound-modules.md) §6). The question guards against files, not against a computer that somebody
else has taken over: a program on it that speaks this protocol can allow a sound too.
