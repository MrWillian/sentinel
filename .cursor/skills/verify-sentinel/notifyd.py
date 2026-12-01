#!/usr/bin/python3
"""Stand-in org.freedesktop.Notifications server for Sentinel verification runs.

Owns the name on the run's private session bus, records every Notify and
CloseNotification as JSON lines, and exposes dev.sentinel.Verify so the harness
can act as the user: Click emits ActionInvoked, Dismiss emits NotificationClosed.

Usage: notifyd.py <log.jsonl> <ready-file>
"""

import json
import os
import sys
import time

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

IFACE = "org.freedesktop.Notifications"
PATH = "/org/freedesktop/Notifications"
CONTROL = "dev.sentinel.Verify"


class Notifications(dbus.service.Object):
    def __init__(self, bus, log_path):
        super().__init__(bus, PATH)
        self.log_path = log_path
        self.last_id = 0
        self.live = {}

    def record(self, entry):
        entry["at"] = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        entry["open"] = sorted(self.live)
        with open(self.log_path, "a", encoding="utf-8") as fh:
            fh.write(json.dumps(entry, ensure_ascii=False) + "\n")

    @dbus.service.method(IFACE, in_signature="susssasa{sv}i", out_signature="u")
    def Notify(self, app_name, replaces_id, icon, summary, body, actions, hints, timeout):
        replaces_id = int(replaces_id)
        if replaces_id and replaces_id in self.live:
            nid = replaces_id
        else:
            self.last_id += 1
            nid = self.last_id
        pairs = [[str(actions[i]), str(actions[i + 1])] for i in range(0, len(actions) - 1, 2)]
        self.live[nid] = {"summary": str(summary), "actions": [p[0] for p in pairs]}
        self.record(
            {
                "event": "notify",
                "id": nid,
                "replaces_id": replaces_id,
                "app_name": str(app_name),
                "summary": str(summary),
                "body": str(body),
                "actions": pairs,
                "urgency": int(hints.get("urgency", 1)),
            }
        )
        return dbus.UInt32(nid)

    @dbus.service.method(IFACE, in_signature="u", out_signature="")
    def CloseNotification(self, id):
        nid = int(id)
        self.live.pop(nid, None)
        self.record({"event": "close_called", "id": nid})
        self.NotificationClosed(dbus.UInt32(nid), dbus.UInt32(3))

    @dbus.service.method(IFACE, in_signature="", out_signature="as")
    def GetCapabilities(self):
        return ["actions", "body", "persistence"]

    @dbus.service.method(IFACE, in_signature="", out_signature="ssss")
    def GetServerInformation(self):
        return ("sentinel-verify", "sentinel", "1.0", "1.2")

    @dbus.service.signal(IFACE, signature="us")
    def ActionInvoked(self, id, action_key):
        pass

    @dbus.service.signal(IFACE, signature="uu")
    def NotificationClosed(self, id, reason):
        pass

    # --- what the user does, driven by the harness ---

    @dbus.service.method(CONTROL, in_signature="us", out_signature="s")
    def Click(self, id, action_key):
        nid, key = int(id), str(action_key)
        known = self.live.get(nid)
        if known is None:
            return "unknown id %d" % nid
        if key not in known["actions"]:
            return "notification %d has no action %s" % (nid, key)
        self.ActionInvoked(dbus.UInt32(nid), key)
        self.record({"event": "click", "id": nid, "key": key})
        return "ok"

    @dbus.service.method(CONTROL, in_signature="uu", out_signature="s")
    def Dismiss(self, id, reason):
        nid = int(id)
        if nid not in self.live:
            return "unknown id %d" % nid
        self.live.pop(nid, None)
        self.NotificationClosed(dbus.UInt32(nid), dbus.UInt32(int(reason)))
        self.record({"event": "dismiss", "id": nid, "reason": int(reason)})
        return "ok"

    @dbus.service.method(CONTROL, in_signature="", out_signature="s")
    def Live(self):
        return json.dumps(self.live, ensure_ascii=False)


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    log_path, ready_path = sys.argv[1], sys.argv[2]
    DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    name = dbus.service.BusName(IFACE, bus, do_not_queue=True)
    server = Notifications(bus, log_path)
    open(log_path, "a", encoding="utf-8").close()
    with open(ready_path, "w", encoding="utf-8") as fh:
        fh.write("%s %d\n" % (bus.get_unique_name(), os.getpid()))
    GLib.MainLoop().run()
    del name, server


if __name__ == "__main__":
    main()
