/**
 * An icon for every Category, chosen by its name: the iPhone app's, drawn
 * and matched the same way (native/src/ui/glyphs.rs and icons.rs, which a
 * test holds these to). One whose name says nothing known gets the tag.
 */

/** Line icons on a 24 grid. */
const ICONS = {
  roller:
    '<rect x="4" y="3.5" width="13" height="5.5" rx="1.5"/><path d="M17 6.2h3v5.3h-8V15"/><rect x="10.2" y="15" width="3.6" height="6" rx="1"/>',
  leaf: '<path d="M8 17.5C5 9 11 4.5 20 4.5 20.5 14 15.5 19 8 17.5zM5 20.5c1-4 4-7.5 8-9.5"/>',
  shield:
    '<path d="M12 3l7.5 3v5.5c0 4.5-3 7.8-7.5 9.5-4.5-1.7-7.5-5-7.5-9.5V6z"/>',
  basket: '<path d="M2 10h20l-2.5 10h-15zM6 10l4-7m8 7-4-7m-4 11v2m4-2v2"/>',
  cup: '<path d="M5 9h11v5a5 5 0 0 1-5 5h-1a5 5 0 0 1-5-5zM16 10.5h1.5a2.2 2.2 0 0 1 0 4.4H16M8.5 3.5v2M12.5 3.5v2"/>',
  fork: '<path d="M4 3v6a3 3 0 0 0 6 0V3M7 3v18M19 3c-3 2-4 5-4 10h4m0-10v18"/>',
  glass:
    '<path d="M7 3.5h10l-.6 5a4.4 4.4 0 0 1-8.8 0zM12 13v7.5M8.5 20.5h7"/>',
  paw: '<path d="M12 12c-3 0-5.5 2.8-5.5 5.3 0 1.8 1.3 2.9 2.9 2.9 1 0 1.5-.4 2.6-.4s1.6.4 2.6.4c1.6 0 2.9-1.1 2.9-2.9C17.5 14.8 15 12 12 12z"/><g fill="currentColor" stroke="none"><circle cx="4.3" cy="11" r="1.9"/><circle cx="9" cy="6" r="2.1"/><circle cx="15" cy="6" r="2.1"/><circle cx="19.7" cy="11" r="1.9"/></g>',
  book: '<path d="M12 6.5C10 5 7 4.5 3.5 4.5v13c3.5 0 6.5.5 8.5 2 2-1.5 5-2 8.5-2v-13C17 4.5 14 5 12 6.5zm0 0v13"/>',
  face: '<circle cx="12" cy="12" r="8.75"/><path d="M9 9.8v.4M15 9.8v.4M8.3 14.2c2 2.6 5.4 2.6 7.4 0"/>',
  dumbbell: '<path d="M7 7.5v9M3.5 10v4M17 7.5v9M20.5 10v4M7 12h10"/>',
  health: '<path d="M10 3h4v7h7v4h-7v7h-4v-7H3v-4h7z"/>',
  scissors:
    '<circle cx="6.5" cy="7" r="2.5"/><circle cx="6.5" cy="17" r="2.5"/><path d="M8.6 8.4L20 17M8.6 15.6L20 7"/>',
  shirt:
    '<path d="M9 4L3.5 6.5 5 11l3-1v10.5h8V10l3 1 1.5-4.5L15 4a3 3 0 0 1-6 0z"/>',
  suitcase:
    '<rect x="3.5" y="7.5" width="17" height="12.5" rx="2.5"/><path d="M8.5 7.5V5A1.5 1.5 0 0 1 10 3.5h4A1.5 1.5 0 0 1 15.5 5v2.5M8.5 7.5V20M15.5 7.5V20"/>',
  car: '<path d="M4 10l2.5-6h11l2.5 6M4 10h16l1 3v5H3v-5zM6 14h2m8 0h2M5 18v2m14-2v2"/>',
  repeat:
    '<path d="M5 11a7 7 0 0 1 12-4l2 2M19 4.5V9h-4.5M19 13a7 7 0 0 1-12 4l-2-2M5 19.5V15h4.5"/>',
  bolt: '<path d="M13 3L5 14h6l-1 7 9-11h-6.5z"/>',
  phone:
    '<rect x="6.5" y="3" width="11" height="18" rx="2.5"/><path d="M11 17.5h2"/>',
  ticket:
    '<path d="M3 6h18v4a2 2 0 0 0 0 4v4H3v-4a2 2 0 0 0 0-4zm12 0v2m0 3v2m0 3v2"/>',
  gift: '<path d="M4.5 11v9.5h15V11M3 7h18v4H3zM12 7v13.5M12 7c-5.5 0-5-4-2.7-4C11.5 3 12 7 12 7zm0 0c5.5 0 5-4 2.7-4C12.5 3 12 7 12 7z"/>',
  heart:
    '<path d="M12 20C6 15.8 3.5 12.6 3.5 9.2A4.7 4.7 0 0 1 12 6.6a4.7 4.7 0 0 1 8.5 2.6c0 3.4-2.5 6.6-8.5 10.8z"/>',
  cash: '<rect x="3" y="6" width="18" height="12" rx="2.5"/><circle cx="12" cy="12" r="2.5"/><path d="M6.5 12h.01M17.5 12h.01"/>',
  bank: '<path d="M2 9l10-6 10 6H2zm2 12h16M6 12v6m6-6v6m6-6v6"/>',
  bill: '<rect x="3" y="4" width="18" height="16" rx="3"/><path d="M7 9h10m-10 5h6"/>',
  box: '<path d="M4 8l8-4.5L20 8v8.5L12 21l-8-4.5zM4 8l8 4.5L20 8M12 12.5V21"/>',
  person:
    '<circle cx="12" cy="8.5" r="3.75"/><path d="M4.75 20a7.25 7.25 0 0 1 14.5 0"/>',
  house: '<path d="m3 11 9-8 9 8m-16-2v11h5v-6h4v6h5V9"/>',
  bag: '<path d="M5 7h14l1.5 14h-17zM9 10V6a3 3 0 0 1 6 0v4"/>',
  tag: '<path d="M4 4.5h7.5L20.5 13l-7.5 7.5L4 11.8zM8.3 8.7v.2"/>',
} as const
export type GlyphName = keyof typeof ICONS

/** The first that fits is it. `*` ends a word's start. */
const BY_WORD: ReadonlyArray<[GlyphName, string]> = [
  [
    'roller',
    'upkeep repair* maintenance renovat* remodel* improvement* hardware furni* decor*',
  ],
  ['leaf', 'garden* lawn yard plant* landscap*'],
  ['shield', 'insur*'],
  ['basket', 'grocer* supermarket* food'],
  ['cup', 'coffee cafe* tea breakfast'],
  [
    'fork',
    'dining restaurant* eating takeout takeaway lunch* dinner* meal* delivery',
  ],
  ['glass', 'drink* bar bars alcohol wine beer liquor'],
  ['paw', 'pet* dog* cat cats vet vets veterinar*'],
  [
    'book',
    'educat* school* tuition college book* class classes course* student*',
  ],
  ['face', 'kid* child* baby babies daycare toy* family'],
  ['dumbbell', 'fitness gym* sport* workout* exercise'],
  ['health', 'health* medic* doctor* dent* pharmac* therap* vision hospital*'],
  ['scissors', 'beauty hair* salon* barber* cosmetic* grooming spa'],
  ['shirt', 'cloth* apparel shoe* laundry'],
  ['suitcase', 'travel* vacation* trip* holiday* hotel* flight* airfare'],
  [
    'car',
    'auto* car cars transport* transit gas fuel parking vehicle* commut* toll* uber taxi* bus train*',
  ],
  ['repeat', 'subscription* streaming membership* software app apps'],
  ['bolt', 'utilit* electric* power energy water heat* sewer'],
  ['phone', 'phone* mobile internet cell* wifi cable'],
  [
    'ticket',
    'entertain* fun movie* concert* event* game* hobb* music leisure recreation',
  ],
  ['gift', 'gift* present* birthday* christmas'],
  ['heart', 'tith* charit* donat* giving church love wedding*'],
  ['cash', 'cash check* atm withdraw* allowance*'],
  ['bank', 'bank* fee* saving* invest* loan* debt* interest retire*'],
  ['bill', 'bill* tax* legal professional office business work postage'],
  ['box', 'big large major electronic* one-off*'],
  ['person', 'personal* self pocket'],
  ['house', 'mortgage* rent hous* home* hoa clean*'],
  ['bag', 'shop* retail store* purchase* amazon stuff'],
]

export function glyphOf(category: string): GlyphName {
  const words = category.toLowerCase().split(/[^\p{L}\p{N}-]+/u)
  const fits = (key: string) =>
    key.endsWith('*')
      ? words.some((w) => w.startsWith(key.slice(0, -1)))
      : words.includes(key)
  return BY_WORD.find(([, keys]) => keys.split(' ').some(fits))?.[0] ?? 'tag'
}

export const glyphBody = (name: GlyphName): string => ICONS[name]
