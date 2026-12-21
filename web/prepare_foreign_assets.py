#!/usr/bin/env python3
"""Ассеты панели чужой державы и стрелок похода.

Источник — extracted/full/ (RUS 1.05, Q2), раскладки `Defs/Screens/PlayWnd/enemy_{realm,kingdom,stats_econ,
stances,roumors}.in2`. Результат коммитится:

  ui/foreign/*.png       картинки Images/Screens/PlayWnd/{Enemy realm,Enemy kingdom}/ под именами NAMES;
                         faiths.png (эмблемы в стене) / faiths_title.png (значок у имени) — шесть вер в ряд, FAITHS
  ui/army/path.png       32 стрелки пути Images/PathArrows/arrow00…31.rle (50×50, 8 в ряд): 0 — на восток,
                         дальше против часовой стрелки
  ui/army/path_end.png   метка цели похода Images/Inscribe/Army/ca-move.rle

Запуск из корня репозитория:  venv/bin/python web/prepare_foreign_assets.py  (нужен Pillow)
"""
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
FULL = os.path.join(ROOT, 'extracted', 'full', 'Images')
OUT = os.path.join(ROOT, 'web', 'assets', 'ui')
EK = 'Screens/PlayWnd/Enemy kingdom/'
ER = 'Screens/PlayWnd/Enemy realm/'
NAMES = {
    'realm_back': ER + 'back.rle',
    'kingdom_back': EK + 'back.rle',
    'plaque': EK + 'plaque.rle',
    'king_frame': EK + 'king_frame.rle',
    'but_economy': EK + 'but_economy.rle',
    'but_rumours': EK + 'but_rumours.rle',
    'but_policy': EK + 'but_policy.rle',
    'marriage': EK + 'marriage.rle',
    'war_peace': EK + 'war-peace.rle',
    'trade': EK + 'trade.rle',
    'nap': EK + 'non-aggression.rle',
    'alliance': EK + 'alliance.rle',
    'rel_bar': EK + 'relations_bar.bmp',
    'rel_pointer': EK + 'relations_pointer.rle',
    'close': EK + 'x.rle',
    'scroll': EK + 'stats/back.rle',
    'separator': EK + 'stats/separator.rle',
    'arrow_l': EK + 'stats/arrow_l.rle',
    'arrow_r': EK + 'stats/arrow_r.rle',
    'coin': 'Screens/PlayWnd/Realm Icons/res/coin.rle',
}
# порядок `ReligionState`: католики, отлучённые, православные зависимые и независимые, мусульмане, язычники
FAITHS = (
    ('rel_catho', 'catholic_l'), ('rel_catho-ex', 'catholic_excommunicated_l'),
    ('rel_ortho', 'orthodox_dependent_l'), ('rel_ortho-indep', 'orthodox_independent_l'),
    ('rel_muslim', 'muslim_l'), ('rel_pagan', 'pagan_l'),
)


def load(rel):
    import numpy as np
    from PIL import Image
    import koh_rle
    p = os.path.join(FULL, rel)
    if p.endswith('.bmp'):
        return Image.open(p).convert('RGBA')
    return Image.fromarray(np.asarray(koh_rle.decode_file(p)[0]))


def sheet(ims, cols):
    from PIL import Image
    w, h = max(i.width for i in ims), max(i.height for i in ims)
    s = Image.new('RGBA', (w * cols, h * ((len(ims) + cols - 1) // cols)), (0, 0, 0, 0))
    for n, im in enumerate(ims):
        s.paste(im, (n % cols * w, n // cols * h))
    return s


def main():
    def save(im, rel):
        p = os.path.join(OUT, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        im.save(p, optimize=True)
    for name, rel in NAMES.items():
        save(load(rel), 'foreign/%s.png' % name)
    save(sheet([load(EK + a + '.rle') for a, _ in FAITHS], 6), 'foreign/faiths.png')
    save(sheet([load('Screens/PlayWnd/Realm Icons/religion/' + b + '.rle') for _, b in FAITHS], 6), 'foreign/faiths_title.png')
    save(sheet([load('PathArrows/arrow%02d.rle' % i) for i in range(32)], 8), 'army/path.png')
    save(load('Inscribe/Army/ca-move.rle'), 'army/path_end.png')
    print('ui/foreign: %d картинок, стрелки пути' % (len(NAMES) + 2))


if __name__ == '__main__':
    main()
