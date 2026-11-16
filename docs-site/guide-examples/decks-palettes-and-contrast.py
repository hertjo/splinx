from splinx import draw as sx

# A light palette derived from one brand colour, its contrast checks, and its swatch sheet.
p = sx.deck.palette(main="#0E7A6D", theme="light")
for c in p.check():
    print(f"{c['pair']:16} {c['ratio']:5.2f} : 1  (needs {c['needed']:g})  {'ok' if c['ok'] else 'TOO LOW'}")
p.save("palette.json")            # sx.deck.new(..., palette_json="palette.json") uses it
p.preview("decks-palettes-and-contrast.png", title="Deck palette from #0E7A6D")
