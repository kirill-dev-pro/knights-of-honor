#!/usr/bin/env python3
"""Большие портреты правителей (`Nobles/Portraits/<раса>/Big`) для свитка предложения и рамка к ним:
`ui/orig/big/<номер>.png` — номера те же, что у `portraits_large.png` (`prepare_court_assets.py`)."""
import glob
import os
import re

from PIL import Image

from prepare_court_assets import PORTRAIT_SETS
from prepare_orig_assets import FULL, OUT, load

P = os.path.join(FULL, 'Nobles', 'Portraits')
D = os.path.join(OUT, 'big')
os.makedirs(D, exist_ok=True)
i = 0
for race, kind in PORTRAIT_SETS:
    # перечень и порядок — от normal+, картинка — из Big
    for f in sorted(glob.glob(os.path.join(P, race, 'normal+', kind + '_*.bmp'))):
        b = os.path.join(P, race, 'Big', os.path.basename(f))
        if os.path.exists(b):
            im = Image.open(b).convert('RGB')
            im.quantize(256, dither=Image.Dither.FLOYDSTEINBERG).save(os.path.join(D, '%d.png' % i), optimize=True)
        else:
            print('нет большого', race, os.path.basename(f))
        i += 1
load(os.path.join(P, 'big_frame.rle')).save(os.path.join(D, 'frame.png'), optimize=True)
print(i, 'портретов')
