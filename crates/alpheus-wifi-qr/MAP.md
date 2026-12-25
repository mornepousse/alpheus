# alpheus-wifi-qr: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs         The Wi-Fi QR card: the connected network's QR code, shown on a card of `alpheus-card`
  main.rs        The Wi-Fi QR program: `alpheus-wifi-qr [--uuid <uuid>]`
  card/          What is shown: the QR code as a picture, and the card's driver with the program around it
    code.rs      The QR code of the payload, as a `Picture` the card draws
    qr/          The program's card: the connected network's QR code, its name and its password in clear, over a dimmed screen
      app.rs     The program around the driver: the arguments, the network read, the card's turn asked, the close timer
  network/       The connected network: its profile and password read through `nmcli`, and the `WIFI:` payload made of them
    key_mgmt.rs  `KeyMgmt`, what the code says the network needs
    nm.rs        The nmcli steps, each through the executor: the Wi-Fi connection, its profile, its password
    payload.rs   The pure half of the program: a profile's `nmcli` lines, and the `WIFI:` string a phone reads
    profile.rs   `Profile`, the connected network's profile, without its password
    refusal.rs   `Refusal`, why no code is made, and what the card says of it
```
