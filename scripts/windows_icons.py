# Windows exports keep the shared macOS artwork square and mask only the ICO.
import argparse
from pathlib import Path
import struct
import zlib

ROOT = Path(__file__).resolve().parents[1]
SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)
PRODUCTS = ('oxshift', 'oxshift-python')


def require(condition, message):
    if not condition:
        raise ValueError(message)


def png_rgba(data):
    width, height, depth, color, compression, filtering, interlace = struct.unpack_from('>IIBBBBB', data, 16)
    require((depth, color, compression, filtering, interlace) == (8, 6, 0, 0, 0), 'expected non-interlaced RGBA PNG')
    packed = bytearray()
    offset = 8
    while offset < len(data):
        length, = struct.unpack_from('>I', data, offset)
        if data[offset + 4:offset + 8] == b'IDAT':
            packed.extend(data[offset + 8:offset + 8 + length])
        offset += length + 12
    raw = zlib.decompress(packed)
    stride = width * 4
    require(len(raw) == height * (stride + 1), 'invalid PNG row length')
    pixels = bytearray()
    previous = bytearray(stride)
    for y in range(height):
        at = y * (stride + 1)
        kind = raw[at]
        require(kind <= 4, 'invalid PNG filter')
        row = bytearray(raw[at + 1:at + 1 + stride])
        for x in range(stride):
            left = row[x - 4] if x >= 4 else 0
            up = previous[x]
            corner = previous[x - 4] if x >= 4 else 0
            prediction = left + up - corner
            distances = (abs(prediction - left), abs(prediction - up), abs(prediction - corner))
            paeth = (left, up, corner)[distances.index(min(distances))]
            row[x] = (row[x] + (0, left, up, (left + up) // 2, paeth)[kind]) & 255
        pixels.extend(row)
        previous = row
    return width, height, bytes(pixels)


def frames(data):
    reserved, kind, count = struct.unpack_from('<HHH', data)
    require((reserved, kind, count) == (0, 1, len(SIZES)), 'invalid ICO header/frame count')
    result = []
    for index in range(count):
        w, h, colors, reserved, planes, bits, length, at = struct.unpack_from('<BBBBHHII', data, 6 + index * 16)
        size = w or 256
        require(size == (h or 256) == SIZES[index] and planes == 1 and bits == 32, 'invalid ICO frame dimensions/format')
        payload = data[at:at + length]
        require(len(payload) == length, 'truncated ICO frame')
        if payload.startswith(b'\x89PNG\r\n\x1a\n'):
            width, height, rgba = png_rgba(payload)
            require(width == height == size, 'PNG dimensions differ from ICO')
        else:
            header, width, height, planes, depth, compression = struct.unpack_from('<IiiHHI', payload)
            require((header, width, height, planes, depth, compression) == (40, size, size * 2, 1, 32, 0), 'invalid ICO bitmap')
            stride = ((size + 31) // 32) * 4
            require(len(payload) == 40 + size * size * 4 + stride * size, 'invalid ICO bitmap length')
            rgba = bytearray()
            for y in range(size):
                row = 40 + (size - y - 1) * size * 4
                for x in range(size):
                    b, g, r, alpha = payload[row + x * 4:row + x * 4 + 4]
                    mask = payload[40 + size * size * 4 + (size - y - 1) * stride + x // 8] & (128 >> (x % 8))
                    require(bool(mask) == (alpha == 0), 'ICO AND mask differs from alpha transparency')
                    require(alpha != 0 or (r, g, b) == (0, 0, 0), 'transparent ICO pixel has nonzero XOR color')
                    rgba.extend((r, g, b, alpha))
        result.append((size, bytes(rgba)))
    return result


def verify_icon(path):
    result = []
    for size, rgba in frames(path.read_bytes()):
        alpha = rgba[3::4]
        corner = max(1, size // 16)
        for y in range(corner):
            for x in range(corner):
                require(all(alpha[yy * size + xx] == 0 for xx, yy in
                            ((x, y), (size - 1 - x, y), (x, size - 1 - y), (size - 1 - x, size - 1 - y))), 'opaque icon corner')
        require(alpha[(size // 2) * size + size // 2] == 255, 'transparent icon center')
        require(any(0 < value < 255 for value in alpha), 'missing antialiased icon edge')
        require(all(alpha[y * size + x] == 255 for y in range(size // 4, size * 3 // 4)
                    for x in range(size // 4, size * 3 // 4)), 'mask damages central artwork')
        result.append({'size': size, 'transparent_corners': True, 'antialiased': True})
    return result


def generate():
    # Optional authoring dependency; validation and packaging use only stdlib.
    from PIL import Image, ImageDraw
    for product in PRODUCTS:
        source = Image.open(ROOT / 'assets/brand' / (product + '.png')).convert('RGBA')
        entries, payloads = [], []
        offset = 6 + 16 * len(SIZES)
        for size in SIZES:
            frame = source.resize((size, size), Image.Resampling.LANCZOS)
            scale = 8
            mask = Image.new('L', (size * scale, size * scale))
            ImageDraw.Draw(mask).rounded_rectangle((0, 0, size * scale - 1, size * scale - 1), radius=size * scale * .23, fill=255)
            frame.putalpha(mask.resize((size, size), Image.Resampling.BOX))
            # DIB at caption sizes; PNG at large Explorer sizes.
            if size >= 128:
                import io
                output = io.BytesIO()
                frame.save(output, format='PNG')
                payload = output.getvalue()
            else:
                stride = ((size + 31) // 32) * 4
                bitmap = bytearray()
                mask_bits = bytearray(stride * size)
                for y in range(size - 1, -1, -1):
                    for x in range(size):
                        r, g, b, alpha = frame.getpixel((x, y))
                        if alpha == 0:
                            r = g = b = 0
                        bitmap.extend((b, g, r, alpha))
                        if alpha == 0:
                            mask_bits[(size - 1 - y) * stride + x // 8] |= 128 >> (x % 8)
                payload = struct.pack('<IiiHHIIiiII', 40, size, size * 2, 1, 32, 0, len(bitmap), 0, 0, 0, 0) + bitmap + mask_bits
            entries.append(struct.pack('<BBBBHHII', size % 256, size % 256, 0, 0, 1, 32, len(payload), offset))
            payloads.append(payload)
            offset += len(payload)
        (ROOT / 'assets/brand' / (product + '.ico')).write_bytes(struct.pack('<HHH', 0, 1, len(SIZES)) + b''.join(entries) + b''.join(payloads))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description='Validate Windows icon frames; regenerate with uv run --with pillow python scripts/windows_icons.py --generate')
    parser.add_argument('--generate', action='store_true')
    if parser.parse_args().generate:
        generate()
    for product in PRODUCTS:
        print(product, verify_icon(ROOT / 'assets/brand' / (product + '.ico')))
