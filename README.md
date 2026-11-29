# CaldavarPatch

Points a **Heroes of Newerth 4.10.1** client at your own server by patching the two server addresses built into `hon_x64.exe`.

CaldavarPatch was written for [**Caldavar**](https://github.com/jxeqoz/Caldavar), the self-hosted HoN server, but works with any server that speaks the HoN master server protocol.

Caldavar builds on **Project KONGOR**, the open-source HoN revival. If this tool helps you, please star their C# projects too: [NEXUS](https://github.com/Project-KONGOR-Open-Source/NEXUS), [COMPEL](https://github.com/Project-KONGOR-Open-Source/COMPEL) and [PK-Server](https://github.com/ProjectKONGOR/PK-Server).

> Heroes of Newerth is the property of its respective owners. CaldavarPatch is not affiliated with them, doesn't contain or distribute any game files, and only modifies the copy of `hon_x64.exe` you point it at.

---

## Contents

- [Why a patch](#why-a-patch)
- [Features](#features)
- [Usage](#usage)
- [Building](#building)
- [How it works](#how-it-works)
- [Patching by hand](#patching-by-hand)
- [License](#license)

---

## Why a patch

`hon_x64.exe` creates two addresses at start-up and hands them to the engine (`k2_x64.dll`):

| Built-in address | Used for | Can a launch argument change it? |
|---|---|---|
| `masterserver.naeu.heroesofnewerth.com` | the default master server | yes, `-masterserver` |
| `client.sea.heroesofnewerth.com` | the Ascension API host | **no** |

Launch arguments can redirect the master server, but nothing can redirect the Ascension host. CaldavarPatch rewrites both, so the client talks only to your server and starts with a plain double-click.

## Features

- Patches both addresses, including the length fields compiled into the machine code
- Finds every patch site by byte signature (AOB) and refuses to touch a file unless each signature occurs exactly once
- Backs up the original as `hon_x64.exe.orig` on the first run
- Can patch again at any time (for example to change the IP) because it always starts from the backup
- `--restore` puts the original back
- Leaves `hon_x64.exe` untouched unless every check passes
- A single small executable that depends only on the Rust standard library and `anyhow`

## Usage

1. Close the game.
2. Run CaldavarPatch with the path to `hon_x64.exe` and your server's address and HTTP port:
   ```powershell
   .\CaldavarPatch.exe "C:\Games\HoN\hon_x64.exe" 127.0.0.1:5555
   ```
   The address can be:
   - `127.0.0.1:5555` when the server runs on the same PC,
   - the server's LAN IP on a local network,
   - its public IP or host name over the internet, such as `203.0.113.10:5555`.

   It must be plain ASCII, without spaces, and at most **30 characters**.
3. Check the output:
   ```
   backup   C:\Games\HoN\hon_x64.exe.orig
   patched  master server     string  file 0x015938  "127.0.0.1:5555"
   patched  master server     length  file 0x009F44  0x25 -> 0x0E
   patched  ascension server  string  file 0x0159E8  "127.0.0.1:5555"
   patched  ascension server  length  file 0x00A49B  0x1E -> 0x0E
   patched  ascension server  copy    file 0x00A504  LEA R8D,[R9-17] -> length 14
   done     C:\Games\HoN\hon_x64.exe now uses 127.0.0.1:5555
   ```
   The `backup` line appears only on the first run.
4. Start `hon_x64.exe` directly.

To undo:

```powershell
.\CaldavarPatch.exe "C:\Games\HoN\hon_x64.exe" --restore
```

**Notes**

- Don't start a patched client through WILLOWMAKER or another updater: it synchronises `hon_x64.exe` back to the original.
- If the game is still running, the patch fails with "is the game still running?" and leaves the file unchanged.
- If CaldavarPatch reports that a signature was not found, or was found more than once, your `hon_x64.exe` isn't the supported build, and the file is left unchanged.

## Building

Install the Rust toolchain from <https://rustup.rs>, then:

```powershell
cargo build --release
```

The executable is `target\release\CaldavarPatch.exe`.

## How it works

### Supported binary

| | |
|---|---|
| File | `hon_x64.exe`, HoN 4.10.1 (Project KONGOR distribution) |
| Size | 199,168 bytes |
| SHA-256 | `64606f458f6aed0c3a8fa91de13167f259a35596ec54e996288d3862bffe53e8` |
| Image base | `0x140000000` |
| `.text` | VA `0x140001000`, file offset `0x400` → file offset = VA − `0x140000C00` |
| `.rdata` | VA `0x140015000`, file offset `0x13800` → file offset = VA − `0x140001800` |

### Where the addresses come from

The launcher's main routine, `FUN_14000AA50` (Ghidra name, called from `0x140009D55`), builds two `std::string` objects:

1. **Master server.** It allocates 48 bytes, sets size 37 and capacity 47, copies 37 bytes of text from `.rdata` plus a terminator, and passes the string to `CSystem::Init`. The engine reads it in `CHost::GetMasterServerAddress` (`k2_x64.dll` `0x1808C2F50`) and `CHost::GetMasterServerIP` (`0x1808C2F70`).
2. **Ascension host.** It allocates 32 bytes, sets size 30 and capacity 31, copies 30 bytes of text plus a terminator, then calls `FUN_140003CB0(K2System + 0x120, text, length)`, which copies it like `std::string::assign`. The engine reads it in `CHost::GetAscensionServerAddress` (`k2_x64.dll` `0x1808C2EA0`).

Master server site:

```
14000AB27  BA 30 00 00 00                       MOV    EDX, 0x30                     ; heap_malloc(48)
14000AB2C  48 8B 0D ED AA 00 00                 MOV    RCX, [m_cMicroHeapManager]
14000AB33  48 8B 09                             MOV    RCX, [RCX]
14000AB36  FF 15 84 AB 00 00                    CALL   [MICRO_ALLOCATOR::heap_malloc]
14000AB3C  48 C7 84 24 B0 00 00 00 25 00 00 00  MOV    qword ptr [RSP+0xB0], 0x25    ; size = 37      <- patch 2
14000AB48  48 C7 84 24 B8 00 00 00 2F 00 00 00  MOV    qword ptr [RSP+0xB8], 0x2F    ; capacity = 47  (leave)
14000AB54  0F 10 05 DD C5 00 00                 MOVUPS XMM0, [0x140017138]           ; text 0..15     <- patch 1 is the text
14000AB5B  0F 11 00                             MOVUPS [RAX], XMM0
14000AB5E  0F 10 0D E3 C5 00 00                 MOVUPS XMM1, [0x140017148]           ; text 16..31
14000AB65  0F 11 48 10                          MOVUPS [RAX+0x10], XMM1
14000AB69  8B 0D E9 C5 00 00                    MOV    ECX, [0x140017158]            ; text 32..35
14000AB6F  89 48 20                             MOV    [RAX+0x20], ECX
14000AB72  0F B6 0D E3 C5 00 00                 MOVZX  ECX, byte ptr [0x14001715C]   ; text 36
14000AB79  88 48 24                             MOV    [RAX+0x24], CL
14000AB7C  C6 40 25 00                          MOV    byte ptr [RAX+0x25], 0x0      ; terminator
```

Ascension site:

```
14000B07B  BA 20 00 00 00                       MOV    EDX, 0x20                     ; heap_malloc(32)
14000B08A  FF 15 30 A6 00 00                    CALL   [MICRO_ALLOCATOR::heap_malloc]
14000B090  48 8B C8                             MOV    RCX, RAX
14000B093  48 C7 84 24 E8 00 00 00 1E 00 00 00  MOV    qword ptr [RSP+0xE8], 0x1E    ; size = 30      <- patch 4
14000B09F  41 B9 1F 00 00 00                    MOV    R9D, 0x1F                     ; capacity = 31  (leave)
14000B0A5  4C 89 8C 24 F0 00 00 00              MOV    [RSP+0xF0], R9
14000B0AD  0F 10 05 34 C1 00 00                 MOVUPS XMM0, [0x1400171E8]           ; text 0..15     <- patch 3 is the text
14000B0B4  0F 11 00                             MOVUPS [RAX], XMM0
14000B0B7  F2 0F 10 0D 39 C1 00 00              MOVSD  XMM1, [0x1400171F8]           ; text 16..23
14000B0BF  F2 0F 11 48 10                       MOVSD  [RAX+0x10], XMM1
14000B0C4  8B 05 36 C1 00 00                    MOV    EAX, [0x140017200]            ; text 24..27
14000B0CA  89 41 18                             MOV    [RCX+0x18], EAX
14000B0CD  0F B7 05 30 C1 00 00                 MOVZX  EAX, word ptr [0x140017204]   ; text 28..29
14000B0D4  66 89 41 1C                          MOV    [RCX+0x1C], AX
14000B0D8  C6 41 1E 00                          MOV    byte ptr [RCX+0x1E], 0x0      ; terminator
   ...
14000B0EE  48 05 20 01 00 00                    ADD    RAX, 0x120                    ; &K2System->ascension
   ...
14000B101  45 8D 41 FF                          LEA    R8D, [R9-0x1]                 ; length = 31-1 <- patch 5
14000B105  48 8B D1                             MOV    RDX, RCX
14000B108  48 8B C8                             MOV    RCX, RAX
14000B10B  E8 A0 8B FF FF                       CALL   FUN_140003CB0                 ; assign(dst, text, length)
```

### The five patches

`L` is the length of the new address, from 1 to 30. The example column is for `127.0.0.1:5555` (`L` = 14 = `0x0E`).

| # | What | AOB (the byte to change is in brackets) | VA | File offset | Original | New value | Example |
|---|---|---|---|---|---|---|---|
| 1 | master text | `6D 61 73 74 65 72 73 65 72 76 65 72 2E 6E 61 65 75 2E 68 65 72 6F 65 73 6F 66 6E 65 77 65 72 74 68 2E 63 6F 6D 00` (`masterserver.naeu.heroesofnewerth.com`) | `0x140017138` | `0x15938` | 37 characters + `00` (38 bytes) | the address, then `00` up to the 38th byte | `31 32 37 2E 30 2E 30 2E 31 3A 35 35 35 35` + 24 × `00` |
| 2 | master size | `48 C7 84 24 B0 00 00 00 [25] 00 00 00 48 C7 84 24 B8 00 00 00 2F 00 00 00` | `0x14000AB44` | `0x9F44` | `25` | `L` | `0E` |
| 3 | Ascension text | `63 6C 69 65 6E 74 2E 73 65 61 2E 68 65 72 6F 65 73 6F 66 6E 65 77 65 72 74 68 2E 63 6F 6D 00` (`client.sea.heroesofnewerth.com`) | `0x1400171E8` | `0x159E8` | 30 characters + `00` (31 bytes) | the address, then `00` up to the 31st byte | `31 32 37 2E 30 2E 30 2E 31 3A 35 35 35 35` + 17 × `00` |
| 4 | Ascension size | `48 C7 84 24 E8 00 00 00 [1E] 00 00 00 41 B9 1F 00 00 00` | `0x14000B09B` | `0xA49B` | `1E` | `L` | `0E` |
| 5 | Ascension copy length | `45 8D 41 [FF] 48 8B D1 48 8B C8 E8` | `0x14000B104` | `0xA504` | `FF` (−1) | `L − 31` as a signed byte, which is `(0xE1 + L) & 0xFF` | `EF` (−17), giving `LEA R8D, [R9-0x11]` |

Why each patch is needed:

- **Text (1, 3):** the code always copies the full original length (37 and 30 bytes), so everything after the new address must be `00`.
- **Size (2, 4):** this is the `std::string` size field. Left alone, the string keeps the old length, with `NUL` characters after the address.
- **Copy length (5):** the Ascension string is copied into `K2System + 0x120` with an explicit length taken from `R9 - 1`, so it must match `L`. The master string is passed as a whole object and doesn't need this.
- **Capacity: leave it (`0x2F`, `0x1F`).** The engine treats a capacity of 15 or less as an inline buffer (the function frees the text only when capacity is above `0xF`). Lowering it would make the engine read the heap pointer as text. That's also why the limit is 30 characters: the new text can't grow past the original.

Compared with the original file, a patched one differs only at `0x9F44`, `0xA49B`, `0xA504` and in the two text ranges starting at `0x15938` and `0x159E8`.

## Patching by hand

You can make the same five changes yourself with any of the tools below. Work on a copy, and check every AOB is found exactly once before you change anything.

### Ghidra

1. **File → Import File** the copy of `hon_x64.exe`, and let auto-analysis run with the defaults.
2. Find each site with **Search → Memory** (`S`). Choose *Hex*, paste the AOB without the brackets, and press *Search All*: there must be exactly one result. You can also press `G` and type the VA.
3. Open **Window → Bytes** and enable editing (the pencil icon). For the two texts, select the string in the Listing and press `C` (*Clear Code Bytes*) first, then type the new bytes in the Bytes window.
4. Type the new bytes from the table. You can use **Patch Instruction** (`Ctrl+Shift+G`) on patches 2, 4 and 5 instead (for example change `0x25` to `0xe`, or `-0x1` to `-0x11`), as long as the instruction keeps its length.
5. Check that the Listing shows `MOV qword ptr [RSP + 0xb0],0xe`, `MOV qword ptr [RSP + 0xe8],0xe` and `LEA R8D,[R9 + -0x11]`.
6. **File → Export Program**, format **Original File**, and save it as `hon_x64.exe`.

### IDA

1. Open the copy of `hon_x64.exe` (PE64) and wait for auto-analysis to finish. The image base is already `0x140000000`.
2. Find each site with **Search → Sequence of bytes** (`Alt+B`). Paste the AOB without the brackets and tick *Find all occurrences*: there must be exactly one result. You can also press `G` and type the VA.
3. **Edit → Patch program → Change byte…** at the VA and type the new bytes. The dialog edits 16 bytes at a time, so do the 38-byte master text in three steps.
4. Check the disassembly: `mov qword ptr [rsp+…], 0Eh` twice and `lea r8d, [r9-11h]`.
5. **Edit → Patch program → Apply patches to input file…**

### Hex editor (HxD or any other)

1. Close the game and back up `hon_x64.exe`.
2. For each row of the table, go to the file offset (`Ctrl+G` in HxD) and check that the original bytes are there. Then overwrite them with the new bytes. Overwrite only: don't insert, or the file size changes.
3. Save. The file must still be exactly 199,168 bytes.

## License

MIT. See [LICENSE](LICENSE).
