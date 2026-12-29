"""Check the ctypes boundary before the full Windows smoke test."""
import ctypes
from ctypes import wintypes
import unittest
from unittest.mock import patch

import smoke_standalone as smoke


class FlyoutHandleTests(unittest.TestCase):
    @patch.object(ctypes, 'windll', create=True)
    def test_dialog_handles_are_wrapped_once(self, windll):
        # Functions with restype HWND return an integer (or None). owned_window
        # converts it to a pointer before passing it on to other Win32 calls.
        user = windll.user32
        owner = 0x100000001
        handles = [owner + n for n in range(1, 5)]
        user.GetDpiForWindow.return_value = 120
        user.GetWindow.return_value = owner
        user.IsWindowVisible.return_value = True
        user.IsWindowEnabled.side_effect = [False] * 4 + [True]
        user.IsWindow.return_value = False
        user.FindWindowExW.side_effect = [v for h in handles for v in (h, None)]
        seen = []

        def client_rect(dialog, rect):
            self.assertIsInstance(dialog, wintypes.HWND)
            seen.append(dialog.value)
            ctypes.cast(rect, ctypes.POINTER(wintypes.RECT)).contents.right = 460
            return True

        def dns_label(dialog, control, text, size):
            self.assertEqual(dialog.value, handles[-1])
            text.value = {15: 'Hệ thống', 16: 'Cloudflare', 17: 'AdGuard'}[control]
            return len(text.value)

        user.GetClientRect.side_effect = client_rect
        user.GetDlgItemTextW.side_effect = dns_label
        with patch('builtins.print'):
            smoke.check_flyouts(owner)
        self.assertEqual(seen, handles)
        self.assertEqual(user.GetDlgItemTextW.call_count, 3)
        self.assertEqual(user.PostMessageW.call_args.args[1:], (0x111, 2, 0))
