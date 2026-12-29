// Canonical book list (USFM ids), English names, and reference aliases.
// Translations may override display names via their own package data.

export const BOOKS = [
  ['GEN', 'Genesis', 'gen ge gn'],
  ['EXO', 'Exodus', 'exo ex exod'],
  ['LEV', 'Leviticus', 'lev le lv'],
  ['NUM', 'Numbers', 'num nu nm nb'],
  ['DEU', 'Deuteronomy', 'deut deu dt'],
  ['JOS', 'Joshua', 'josh jos jsh'],
  ['JDG', 'Judges', 'judg jdg jg jdgs'],
  ['RUT', 'Ruth', 'rut ru rth'],
  ['1SA', '1 Samuel', '1sam 1sa 1sm'],
  ['2SA', '2 Samuel', '2sam 2sa 2sm'],
  ['1KI', '1 Kings', '1kgs 1ki 1kg'],
  ['2KI', '2 Kings', '2kgs 2ki 2kg'],
  ['1CH', '1 Chronicles', '1chr 1ch 1chron'],
  ['2CH', '2 Chronicles', '2chr 2ch 2chron'],
  ['EZR', 'Ezra', 'ezr'],
  ['NEH', 'Nehemiah', 'neh ne'],
  ['EST', 'Esther', 'est esth es'],
  ['JOB', 'Job', 'jb'],
  ['PSA', 'Psalms', 'ps psa psalm pss psm'],
  ['PRO', 'Proverbs', 'prov pro pr prv'],
  ['ECC', 'Ecclesiastes', 'eccl ecc ec qoh'],
  ['SNG', 'Song of Solomon', 'song sng sos songofsongs canticles'],
  ['ISA', 'Isaiah', 'isa is'],
  ['JER', 'Jeremiah', 'jer je jr'],
  ['LAM', 'Lamentations', 'lam la'],
  ['EZK', 'Ezekiel', 'ezek eze ezk'],
  ['DAN', 'Daniel', 'dan da dn'],
  ['HOS', 'Hosea', 'hos ho'],
  ['JOL', 'Joel', 'jl joe'],
  ['AMO', 'Amos', 'am amo'],
  ['OBA', 'Obadiah', 'obad ob oba'],
  ['JON', 'Jonah', 'jon jnh'],
  ['MIC', 'Micah', 'mic mc'],
  ['NAM', 'Nahum', 'nah na nam'],
  ['HAB', 'Habakkuk', 'hab hb'],
  ['ZEP', 'Zephaniah', 'zeph zep zp'],
  ['HAG', 'Haggai', 'hag hg'],
  ['ZEC', 'Zechariah', 'zech zec zc'],
  ['MAL', 'Malachi', 'mal ml'],
  ['MAT', 'Matthew', 'matt mat mt'],
  ['MRK', 'Mark', 'mrk mk mr'],
  ['LUK', 'Luke', 'luk lk'],
  ['JHN', 'John', 'jhn jn joh'],
  ['ACT', 'Acts', 'act ac'],
  ['ROM', 'Romans', 'rom ro rm'],
  ['1CO', '1 Corinthians', '1cor 1co'],
  ['2CO', '2 Corinthians', '2cor 2co'],
  ['GAL', 'Galatians', 'gal ga'],
  ['EPH', 'Ephesians', 'eph ephes'],
  ['PHP', 'Philippians', 'phil php pp'],
  ['COL', 'Colossians', 'col'],
  ['1TH', '1 Thessalonians', '1thess 1th 1thes'],
  ['2TH', '2 Thessalonians', '2thess 2th 2thes'],
  ['1TI', '1 Timothy', '1tim 1ti 1tm'],
  ['2TI', '2 Timothy', '2tim 2ti 2tm'],
  ['TIT', 'Titus', 'tit ti'],
  ['PHM', 'Philemon', 'philem phm phlm'],
  ['HEB', 'Hebrews', 'heb'],
  ['JAS', 'James', 'jas jm jam'],
  ['1PE', '1 Peter', '1pet 1pe 1pt'],
  ['2PE', '2 Peter', '2pet 2pe 2pt'],
  ['1JN', '1 John', '1john 1jn 1jo 1joh'],
  ['2JN', '2 John', '2john 2jn 2jo 2joh'],
  ['3JN', '3 John', '3john 3jn 3jo 3joh'],
  ['JUD', 'Jude', 'jud jd'],
  ['REV', 'Revelation', 'rev re rv revelations apocalypse'],
  // Deuterocanonical / Septuagint books (USFM ids)
  ['TOB', 'Tobit', 'tob tb'],
  ['JDT', 'Judith', 'jdt jdth'],
  ['ESG', 'Esther (Greek)', 'esg gkesth greekesther'],
  ['ADE', 'Additions to Esther', 'ade addesth additionstoesther'],
  ['WIS', 'Wisdom of Solomon', 'wis ws wisdom'],
  ['SIR', 'Sirach', 'sir ecclus ecclesiasticus'],
  ['BAR', 'Baruch', 'bar'],
  ['LJE', 'Letter of Jeremiah', 'lje epjer letterofjeremiah'],
  ['S3Y', 'Prayer of Azariah and the Song of the Three', 's3y prazar azariah songofthree'],
  ['SUS', 'Susanna', 'sus'],
  ['BEL', 'Bel and the Dragon', 'bel'],
  ['1MA', '1 Maccabees', '1macc 1ma 1mac'],
  ['2MA', '2 Maccabees', '2macc 2ma 2mac'],
  ['3MA', '3 Maccabees', '3macc 3ma 3mac'],
  ['4MA', '4 Maccabees', '4macc 4ma 4mac'],
  ['1ES', '1 Esdras', '1esd 1es'],
  ['MAN', 'Prayer of Manasseh', 'man prman manasseh'],
  ['PS2', 'Psalm 151', 'ps2 ps151 psalm151'],
  ['DAG', 'Daniel (Greek)', 'dag gkdan greekdaniel'],
  ['2ES', '2 Esdras', '2esd 2es 4ezra'],
].map(([id, name, aliases]) => ({ id, name, aliases: aliases.split(' ') }));

export const BOOK_BY_ID = new Map(BOOKS.map((b) => [b.id, b]));

/** Books with a single chapter: "Jude 5" means verse 5. */
export const SINGLE_CHAPTER = new Set(['OBA', 'PHM', '2JN', '3JN', 'JUD']);

export function bookName(id) {
  return BOOK_BY_ID.get(id)?.name ?? id;
}

/** Traditional Jewish order of the Tanakh: Torah, Nevi'im, Ketuvim. */
export const TANAKH_ORDER = [
  'GEN', 'EXO', 'LEV', 'NUM', 'DEU',
  'JOS', 'JDG', '1SA', '2SA', '1KI', '2KI', 'ISA', 'JER', 'EZK',
  'HOS', 'JOL', 'AMO', 'OBA', 'JON', 'MIC', 'NAM', 'HAB', 'ZEP', 'HAG', 'ZEC', 'MAL',
  'PSA', 'PRO', 'JOB', 'SNG', 'RUT', 'LAM', 'ECC', 'EST', 'DAN', 'EZR', 'NEH', '1CH', '2CH',
];

/** Hebrew book names for Tanakh packages. */
export const HEBREW_NAMES = {
  GEN: 'בראשית', EXO: 'שמות', LEV: 'ויקרא', NUM: 'במדבר', DEU: 'דברים',
  JOS: 'יהושע', JDG: 'שופטים', '1SA': 'שמואל א', '2SA': 'שמואל ב', '1KI': 'מלכים א', '2KI': 'מלכים ב',
  ISA: 'ישעיהו', JER: 'ירמיהו', EZK: 'יחזקאל', HOS: 'הושע', JOL: 'יואל', AMO: 'עמוס', OBA: 'עובדיה',
  JON: 'יונה', MIC: 'מיכה', NAM: 'נחום', HAB: 'חבקוק', ZEP: 'צפניה', HAG: 'חגי', ZEC: 'זכריה', MAL: 'מלאכי',
  PSA: 'תהלים', PRO: 'משלי', JOB: 'איוב', SNG: 'שיר השירים', RUT: 'רות', LAM: 'איכה', ECC: 'קהלת',
  EST: 'אסתר', DAN: 'דניאל', EZR: 'עזרא', NEH: 'נחמיה', '1CH': 'דברי הימים א', '2CH': 'דברי הימים ב',
};
