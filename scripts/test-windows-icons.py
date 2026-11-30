from pathlib import Path
import struct
import tempfile
import unittest

import windows_icons as icons


class RoundedWindowsIcons(unittest.TestCase):
    def test_both_products_have_all_caption_and_shell_frames(self):
        for product in icons.PRODUCTS:
            with self.subTest(product=product):
                result = icons.verify_icon(icons.ROOT / 'assets/brand' / (product + '.ico'))
                self.assertEqual([frame['size'] for frame in result], list(icons.SIZES))

    def test_opaque_corner_regression_is_rejected_even_with_matching_and_mask(self):
        data = bytearray((icons.ROOT / 'assets/brand/oxshift.ico').read_bytes())
        length, at = struct.unpack_from('<II', data, 14)
        # Top-left pixel in the bottom-up 16px DIB, with its matching AND bit.
        data[at + 40 + 15 * 16 * 4 + 3] = 255
        data[at + 40 + 16 * 16 * 4 + 15 * 4] &= 0x7f
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'square.ico'
            path.write_bytes(data)
            with self.assertRaisesRegex(ValueError, 'opaque icon corner'):
                icons.verify_icon(path)

    def test_legacy_and_mask_must_agree_with_alpha(self):
        data = bytearray((icons.ROOT / 'assets/brand/oxshift.ico').read_bytes())
        length, at = struct.unpack_from('<II', data, 14)
        data[at + 40 + 16 * 16 * 4] ^= 128
        with self.assertRaisesRegex(ValueError, 'AND mask'):
            icons.frames(data)

    def test_transparent_dib_pixels_cannot_xor_the_background(self):
        data = bytearray((icons.ROOT / 'assets/brand/oxshift.ico').read_bytes())
        length, at = struct.unpack_from('<II', data, 14)
        data[at + 40 + 15 * 16 * 4] = 255
        with self.assertRaisesRegex(ValueError, 'XOR color'):
            icons.frames(data)

    def test_products_keep_distinct_artwork(self):
        platform, python = [icons.frames((icons.ROOT / 'assets/brand' / (product + '.ico')).read_bytes())
                            for product in icons.PRODUCTS]
        for (size, first), (_, second) in zip(platform, python):
            with self.subTest(size=size):
                self.assertEqual(first[3::4], second[3::4])
                self.assertNotEqual(first, second)


if __name__ == '__main__':
    unittest.main()
