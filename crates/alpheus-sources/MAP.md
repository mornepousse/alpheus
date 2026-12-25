# alpheus-sources: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                     The readers below the buses: resources, backlight, sound and PipeWire, and source supervision
  backlight.rs               The laptop's backlight level, read on demand from sysfs, never watched
  panel_scope.rs             `PanelScope`, what a reading for the quick panel covers: closed, the row, the detail
  bluetooth/                 Bluetooth as BlueZ tells it, and the calls the panel orders
    bt_adapter.rs            `BtAdapter`, the first adapter as the panel reads it
    bt_device.rs             `BtDevice`, a connected device as the bar shows it: its name and its battery
    bt_entry.rs              `BtEntry`, a device the panel lists
    bt_kind.rs               `BtKind`, what a device is, from BlueZ's `Icon`
    bt_scope.rs              `BtScope`, what the quick panel's Bluetooth reading covers
    bt_state.rs              `BtState`, what BlueZ says of Bluetooth, for the bar
    bt_view.rs               `BtView`, the panel's Bluetooth view: the adapter and the devices
    act/                     Bluetooth's acting connection as plain data, with no D-Bus in it
      act_call.rs            `ActCall`, one action on BlueZ, as the panel asks it
      act_error.rs           `ActError`, why a call on BlueZ did not succeed
      act_method.rs          `ActMethod`, every method the Bluetooth actions connection may call
      agent_id.rs            `AgentId`, an agent call waiting for the connection's reply
      agent_reply.rs         `AgentReply`, the agent's answer to one of BlueZ's requests
      agent_request.rs       `AgentRequest`, what BlueZ asks the agent
  network/                   The network as NetworkManager tells it: the link, Wi-Fi, the VPNs, the uplink and the portal
    link.rs                  `Link`, the kind of the primary connection
    net_state.rs             `NetState`, what NetworkManager says of the network, for the bar
    portal_ask.rs            What the network's state asks of the Wi-Fi detail: plain data the quick panel reads
    reach.rs                 `Reach`, what the bar shows of NetworkManager's connectivity
    saved.rs                 `Saved`, a saved connection the panel reads: Wi-Fi or VPN, never a secret
    uplink.rs                What carries the machine, as automatic Shield judges it, with no network's name in it
    vpn/                     The VPNs as the quick panel reads them: the saved profiles and the active connections
      active_vpn.rs          `ActiveVpn`, an active VPN connection: its profile's uuid and its state
      vpn_kind.rs            `VpnKind`, a VPN profile's kind: WireGuard or a plugin's
      vpn_profile.rs         `VpnProfile`, a saved VPN profile
      vpn_scope.rs           `VpnScope`, what the quick panel's VPN reading covers
      vpn_state.rs           `VpnState`, what the quick panel's VPN reading holds
    wifi/                    Wi-Fi as the quick panel reads it: the device, the access points, the saved profiles
      access_point.rs        `AccessPoint`, a visible access point as the panel uses it
      saved_wifi.rs          `SavedWifi`, a saved Wi-Fi profile: its uuid and SSID, never its secrets
      security.rs            `Security`, an access point's security, from NetworkManager's flags
      wifi_device.rs         `WifiDevice`, the first Wi-Fi device NetworkManager lists
      wifi_scope.rs          `WifiScope`, what the quick panel's Wi-Fi reading covers
      wifi_state.rs          `WifiState`, the quick panel's Wi-Fi, only while the panel is open
  power/                     The power profiles as power-profiles-daemon tells them
    profile.rs               `Profile`, a power profile power-profiles-daemon offers
    profile_state.rs         `ProfileState`, what power-profiles-daemon says: the active profile and those offered
  resources/                 The resources: the reader of /proc and /sys, and the samples the bar keeps
    gpu_busy.rs              `GpuBusy`, the GPU usage in percent, and how it was read
    history.rs               `History`, the last 60 samples in a fixed ring, for the graphs
    net_rate.rs              `NetRate`, the network throughput since the previous reading
    readings.rs              `Resources`, the latest reading and the history the bar keeps
    sample.rs                `Sample`, one reading of /proc and /sys
    reader/                  Resources, read from /proc and /sys with no command, on the event loop
      cpu_times.rs           `CpuTimes`, the aggregate line of /proc/stat, and the CPU use between two of them
      gpu.rs                 The GPU's usage from its card's sysfs files, and the pass that keeps a sleeping card asleep
      gpu_driver.rs          `GpuDriver`, the drivers whose cards offer a usage figure without root
      gpu_usage.rs           `GpuUsage`, the card read for usage, and the cadence of its reads
      memory.rs              What /proc/meminfo says: the memory in use and installed, in tenths of GiB
      net.rs                 The network and disk figures read from /proc and statvfs
      roots.rs               `Roots`, where the reader looks: the root, the home, the filesystem call
      stat_fs.rs             `StatFs`, `statvfs(3)` made injectable
      temp.rs                Temperature files: the hwmon and thermal-zone sensors a CPU or a GPU is read from, picked by name
  session/                   What the session bus fills: the players, the tray, a decoded value, the notification centre's door
    centre.rs                What the notification server asks of whoever decides about a notification
    clamp.rs                 What a notification's text goes through before it is kept: the decoder's clamp
    value.rs                 A decoded D-Bus variant: what the codec hands to whoever folds a player's properties
    wire.rs                  `Wire`, what the notification centre tells the wire to emit
    players/                 The MPRIS players the bus follows, as the wire tells them, bounded and pure
      applied.rs             `Applied`, what `Players::apply` did
      caps.rs                `Caps`, what a player says it can do now
      need.rs                `Need`, what a change asks the D-Bus side to do next
      player.rs              `Player`, one MPRIS player and what is known about it
      position_sync.rs       `PositionSync`, a position read from a player at an instant
      status.rs              `Status`, what a player is doing
      track.rs               What a player says about its track, decoded from MPRIS `Metadata`
    tray/                    What the tray says, normalised for the bar: an item's key, status, pointer events and glyph
      gesture.rs             `Gesture`, what the pointer did on a tray icon
      glyphs.rs              The glyphs of the tray's known applications
      icon.rs                `Icon`, what a tray item is drawn with
      item_key.rs            `ItemKey`, a tray item: its owner's unique name and its object path
      orientation.rs         `Orientation`, the axis of a scroll on a tray icon
      status.rs              `Status`, a tray item's status as StatusNotifierItem tells it
      tray_icon.rs           `TrayIcon`, what the bar draws for one item
  sound/                     The sound: the PipeWire graph, the pw-dump session that follows it, and the state it publishes
    device_name.rs           `DeviceName`, a default device's node name and what a person reads
    headset.rs               `Headset`, the default sink's Bluetooth device and the profile of each mode
    headset_mode.rs          `HeadsetMode`, a Bluetooth headset's two modes: Hi-Fi or call
    session.rs               Sound: the supervised `pw-dump -m -N -R` child, read on this source's thread
    sink.rs                  `Sink`, an audio output the quick panel lists
    sound_state.rs           `SoundState`, the default output and input as the bar and the OSD read them
    pipewire/                PipeWire as `pw-dump -m` describes it, kept as each sink's and source's volume and label
      bt.rs                  The bluez5 devices and their profiles, for the headset row
      capture.rs             Who holds the microphone, the camera and the screen, read from the capture graph
      follow.rs              Reading `pw-dump -m`'s output array by array into the model
      frame.rs               `Arrays`, `pw-dump -m`'s output cut into its top-level JSON arrays, each in one reused buffer
      graph.rs               The capture graph the privacy rules read, kept only by a model built for privacy
      graph_link.rs          `GraphLink`, a link between two nodes as the privacy rules need it
      graph_node.rs          `GraphNode`, a node as the privacy rules need it
      scope.rs               `Scope`, who reads the published state: what is published follows it
      sound.rs               The sound model: sinks, sources and the defaults the `default` metadata names, with their volumes and labels
      tap.rs                 What the sound thread shares with the loop: the model, behind a lock, and whether the quick panel is open
      wire/                  The shapes `pw-dump -m` prints, as far as alpheus reads them
        info.rs              `Info`, an object's `info`: its props and its params
        lenient.rs           The lenient readers of the wire: a field of a wrong type reads None and fails nothing
        meta_entry.rs        `MetaEntry`, one metadata entry, everything optional
        meta_props.rs        `MetaProps`, the props of a metadata object
        node_props.rs        `NodeProps`, the props of a node the sound model reads
        object.rs            `Object`, one object of a pw-dump array
        params.rs            `Params`, the params of an object: its props and its profiles
        profile_param.rs     `ProfileParam`, one profile of a device, every field lenient
        props_param.rs       `PropsParam`, a node's `Props` param: its volumes and its mute
        privacy/             The wire's twins for a model built for privacy: the same shapes plus what the privacy rules read
          privacy_info.rs    `PrivacyInfo`, `Info`'s twin for a model built for privacy
          privacy_object.rs  `PrivacyObject`, `Object`'s twin for a model built for privacy
          privacy_props.rs   `PrivacyProps`, `NodeProps` and what the privacy rules read
  supervise/                 The supervision of a source thread: the backoff, the guard, the spawn
    backoff.rs               `Backoff`, the delay before a source that went down is started again
    source.rs                The supervision every source thread shares: the backoff, the guard that shows the outage, the spawn
```
