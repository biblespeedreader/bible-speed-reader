"""Mission page wording of 2026-12-19 (publisher approved): the new second sentence of the mission
line, "We are not accepting open donations at this time." in Giving, and the "Our accounts" box
after the scam warning, in every site language. Re-runnable: pages already done are left alone.

    python3 -I tools/site-accounts.py
"""
import os
import re
import sys

PAGES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site", "pages")

# The project's own accounts (publisher, 2026-12-19). Acts Social has no web address, only the handle.
LINKS = [
    ("Facebook", "https://www.facebook.com/biblespeedreader/", "facebook.com/biblespeedreader"),
    ("Instagram", "https://www.instagram.com/biblespeedreader/", "instagram.com/biblespeedreader"),
    ("X", "https://x.com/biblespeedreadr", "x.com/biblespeedreadr"),
    ("YouTube", "https://www.youtube.com/@BibleSpeedReader", "youtube.com/@BibleSpeedReader"),
    ("TikTok", "https://www.tiktok.com/@bible.speed.reade", "tiktok.com/@bible.speed.reade"),
    ("Acts Social", None, "@biblespeedreader"),
]

# L: the mission line's new second sentence. G: Giving's first sentence. H, A1, A2: the accounts box.
T = {
"en": dict(L="Our first focus is a Bible app for everyone, but we've put special effort into making it safer to reach the parts of the world where it is hardest to own a Bible.",
  G=None, H="Our accounts.", A1="Bible Speed Reader is on Facebook, Instagram, X, YouTube, TikTok and Acts Social. These are our only accounts:",
  A2="Any other account using our name is not ours. These pages may earn money from the platforms; it goes only to fund the project, such as hardware, servers and internet services. We are not accepting open donations at this time."),
"ar": dict(L="نركّز أولًا على تطبيق للكتاب المقدس للجميع، لكننا بذلنا جهدًا خاصًا لجعله أكثر أمانًا في الوصول إلى أنحاء العالم التي يصعب فيها اقتناء الكتاب المقدس أكثر من غيرها.",
  G="لا نقبل تبرعات عامة في الوقت الحالي.", H="حساباتنا.", A1="Bible Speed Reader موجود على Facebook وInstagram وX وYouTube وTikTok وActs Social. هذه هي حساباتنا الوحيدة:",
  A2="أي حساب آخر يستخدم اسمنا ليس لنا. قد تربح هذه الصفحات مالًا من المنصات، ويُستخدم فقط لتمويل المشروع، مثل الأجهزة والخوادم وخدمات الإنترنت. لا نقبل تبرعات عامة في الوقت الحالي."),
"bn": dict(L="আমাদের প্রথম লক্ষ্য সবার জন্য একটি বাইবেল অ্যাপ, তবে বিশ্বের যেসব জায়গায় বাইবেল রাখা সবচেয়ে কঠিন, সেখানে আরও নিরাপদে পৌঁছানোর জন্য আমরা বিশেষ চেষ্টা করেছি।",
  G="আমরা এই মুহূর্তে সাধারণ দান গ্রহণ করছি না।", H="আমাদের অ্যাকাউন্ট।", A1="Bible Speed Reader আছে Facebook, Instagram, X, YouTube, TikTok এবং Acts Social-এ। এগুলোই আমাদের একমাত্র অ্যাকাউন্ট:",
  A2="আমাদের নাম ব্যবহার করা অন্য কোনো অ্যাকাউন্ট আমাদের নয়। এই পেজগুলো প্ল্যাটফর্ম থেকে টাকা আয় করতে পারে; সেই টাকা শুধু প্রকল্পের কাজে ব্যয় হয়, যেমন হার্ডওয়্যার, সার্ভার ও ইন্টারনেট সেবা। আমরা এই মুহূর্তে সাধারণ দান গ্রহণ করছি না।"),
"ceb": dict(L="Ang among unang gitutokan mao ang usa ka Bible app alang sa tanan, apan naghimo mi ug espesyal nga paningkamot aron mas luwas kini nga makaabot sa mga bahin sa kalibutan diin labing lisod ang pagbaton ug Biblia.",
  G="Dili pa mi modawat ug bukas nga mga donasyon karon.", H="Among mga account.", A1="Ang Bible Speed Reader anaa sa Facebook, Instagram, X, YouTube, TikTok ug Acts Social. Kini ra ang among mga account:",
  A2="Ang bisan unsang laing account nga naggamit sa among ngalan dili amoa. Kini nga mga page mahimong makakita ug kuwarta gikan sa mga plataporma; gamiton lang kini sa pagpondo sa proyekto, sama sa hardware, mga server ug serbisyo sa internet. Dili pa mi modawat ug bukas nga mga donasyon karon."),
"ckb": dict(L="یەکەم سەرنجمان ئەپێکی کتێبی پیرۆزە بۆ هەمووان، بەڵام هەوڵێکی تایبەتمان داوە بۆ ئەوەی بە شێوەیەکی سەلامەتتر بگاتە ئەو بەشانەی جیهان کە تێیاندا هەبوونی کتێبی پیرۆز قورسترە.",
  G="لە ئێستادا بەخشینی گشتی وەرناگرین.", H="هەژمارەکانمان.", A1="Bible Speed Reader لەسەر Facebook و Instagram و X و YouTube و TikTok و Acts Social هەیە. ئەمانە تەنها هەژمارەکانی ئێمەن:",
  A2="هەر هەژمارێکی تر کە ناوی ئێمە بەکاردەهێنێت هی ئێمە نییە. ئەم پەڕانە لەوانەیە لە پلاتفۆرمەکانەوە پارە پەیدا بکەن؛ ئەو پارەیە تەنها بۆ پاڵپشتی پرۆژەکە بەکاردێت، وەک ئامێر و سێرڤەر و خزمەتگوزاریی ئینتەرنێت. لە ئێستادا بەخشینی گشتی وەرناگرین."),
"cs": dict(L="Naším prvním cílem je biblická aplikace pro každého, ale vynaložili jsme zvláštní úsilí, aby se bezpečněji dostala do těch částí světa, kde je nejtěžší Bibli vlastnit.",
  G="V tuto chvíli nepřijímáme veřejné dary.", H="Naše účty.", A1="Bible Speed Reader najdete na Facebooku, Instagramu, X, YouTube, TikToku a Acts Social. Toto jsou naše jediné účty:",
  A2="Žádný jiný účet používající naše jméno není náš. Tyto stránky mohou od platforem vydělávat peníze; ty jdou pouze na financování projektu, například na hardware, servery a internetové služby. V tuto chvíli nepřijímáme veřejné dary."),
"da": dict(L="Vores første fokus er en bibel-app til alle, men vi har gjort en særlig indsats for, at den mere sikkert kan nå de dele af verden, hvor det er sværest at eje en bibel.",
  G="Vi tager ikke imod åbne donationer på nuværende tidspunkt.", H="Vores konti.", A1="Bible Speed Reader er på Facebook, Instagram, X, YouTube, TikTok og Acts Social. Dette er vores eneste konti:",
  A2="Enhver anden konto, der bruger vores navn, er ikke vores. Disse sider kan tjene penge fra platformene; pengene går kun til at finansiere projektet, for eksempel hardware, servere og internettjenester. Vi tager ikke imod åbne donationer på nuværende tidspunkt."),
"de": dict(L="Unser erster Schwerpunkt ist eine Bibel-App für alle, aber wir haben uns besonders darum bemüht, dass sie die Teile der Welt sicherer erreicht, in denen es am schwersten ist, eine Bibel zu besitzen.",
  G="Wir nehmen derzeit keine offenen Spenden an.", H="Unsere Konten.", A1="Bible Speed Reader ist auf Facebook, Instagram, X, YouTube, TikTok und Acts Social. Das sind unsere einzigen Konten:",
  A2="Jedes andere Konto, das unseren Namen verwendet, gehört nicht zu uns. Diese Seiten können über die Plattformen Geld verdienen; es dient nur der Finanzierung des Projekts, etwa für Hardware, Server und Internetdienste. Wir nehmen derzeit keine offenen Spenden an."),
"eo": dict(L="Nia unua celo estas Biblia aplikaĵo por ĉiuj, sed ni speciale klopodis, ke ĝi pli sekure atingu la partojn de la mondo, kie estas plej malfacile posedi Biblion.",
  G="Ni nuntempe ne akceptas publikajn donacojn.", H="Niaj kontoj.", A1="Bible Speed Reader estas ĉe Facebook, Instagram, X, YouTube, TikTok kaj Acts Social. Jen niaj solaj kontoj:",
  A2="Ĉiu alia konto, kiu uzas nian nomon, ne estas nia. Ĉi tiuj paĝoj eble gajnos monon de la platformoj; ĝi iras nur por financi la projekton, ekzemple por aparataro, serviloj kaj interretaj servoj. Ni nuntempe ne akceptas publikajn donacojn."),
"es": dict(L="Nuestro primer enfoque es una aplicación bíblica para todos, pero hemos puesto un esfuerzo especial en que llegue de forma más segura a las partes del mundo donde es más difícil tener una Biblia.",
  G="En este momento no aceptamos donaciones abiertas.", H="Nuestras cuentas.", A1="Bible Speed Reader está en Facebook, Instagram, X, YouTube, TikTok y Acts Social. Estas son nuestras únicas cuentas:",
  A2="Cualquier otra cuenta que use nuestro nombre no es nuestra. Estas páginas pueden generar dinero en las plataformas; se usa solo para financiar el proyecto, por ejemplo en equipos, servidores y servicios de internet. En este momento no aceptamos donaciones abiertas."),
"et": dict(L="Meie esmane eesmärk on piibliäpp kõigile, kuid oleme teinud erilisi jõupingutusi, et see jõuaks turvalisemalt neisse maailma paikadesse, kus Piiblit on kõige raskem omada.",
  G="Me ei võta praegu vastu avalikke annetusi.", H="Meie kontod.", A1="Bible Speed Reader on olemas Facebookis, Instagramis, X-is, YouTube'is, TikTokis ja Acts Socialis. Need on meie ainsad kontod:",
  A2="Ükski teine meie nime kasutav konto ei ole meie oma. Need lehed võivad platvormidelt raha teenida; see läheb ainult projekti rahastamiseks, näiteks riistvarale, serveritele ja internetiteenustele. Me ei võta praegu vastu avalikke annetusi."),
"fa": dict(L="تمرکز اول ما یک اپ کتاب‌مقدس برای همه است، اما تلاش ویژه‌ای کرده‌ایم تا با امنیت بیشتری به بخش‌هایی از جهان برسد که داشتن کتاب‌مقدس در آنجا از همه سخت‌تر است.",
  G="در حال حاضر کمک‌های مالی عمومی نمی‌پذیریم.", H="حساب‌های ما.", A1="Bible Speed Reader در Facebook، Instagram، X، YouTube، TikTok و Acts Social حضور دارد. این‌ها تنها حساب‌های ما هستند:",
  A2="هر حساب دیگری که از نام ما استفاده کند متعلق به ما نیست. این صفحه‌ها ممکن است از پلتفرم‌ها درآمد داشته باشند؛ این درآمد فقط صرف هزینه‌های پروژه می‌شود، مانند سخت‌افزار، سرورها و خدمات اینترنت. در حال حاضر کمک‌های مالی عمومی نمی‌پذیریم."),
"fi": dict(L="Ensisijainen tavoitteemme on raamattusovellus kaikille, mutta olemme nähneet erityistä vaivaa, jotta se tavoittaisi turvallisemmin ne maailman kolkat, joissa Raamatun omistaminen on vaikeinta.",
  G="Emme tällä hetkellä ota vastaan avoimia lahjoituksia.", H="Tilimme.", A1="Bible Speed Reader löytyy Facebookista, Instagramista, X:stä, YouTubesta, TikTokista ja Acts Socialista. Nämä ovat ainoat tilimme:",
  A2="Mikään muu nimeämme käyttävä tili ei ole meidän. Nämä sivut voivat ansaita rahaa alustoilta; se käytetään vain hankkeen rahoittamiseen, esimerkiksi laitteisiin, palvelimiin ja internetpalveluihin. Emme tällä hetkellä ota vastaan avoimia lahjoituksia."),
"fr": dict(L="Notre premier objectif est une application biblique pour tous, mais nous avons fait un effort particulier pour qu’elle atteigne plus sûrement les régions du monde où il est le plus difficile de posséder une Bible.",
  G="Nous n’acceptons pas de dons publics pour le moment.", H="Nos comptes.", A1="Bible Speed Reader est présent sur Facebook, Instagram, X, YouTube, TikTok et Acts Social. Ce sont nos seuls comptes :",
  A2="Tout autre compte utilisant notre nom n’est pas le nôtre. Ces pages peuvent rapporter de l’argent grâce aux plateformes ; il sert uniquement à financer le projet, par exemple le matériel, les serveurs et les services internet. Nous n’acceptons pas de dons publics pour le moment."),
"gu": dict(L="અમારું પ્રથમ ધ્યાન દરેક માટે બાઇબલ એપ છે, પરંતુ જ્યાં બાઇબલ રાખવું સૌથી મુશ્કેલ છે તે દુનિયાના ભાગો સુધી તે વધુ સલામત રીતે પહોંચે તે માટે અમે વિશેષ પ્રયત્ન કર્યો છે.",
  G="અમે હાલમાં ખુલ્લાં દાન સ્વીકારતા નથી.", H="અમારાં એકાઉન્ટ.", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok અને Acts Social પર છે. આ જ અમારાં એકમાત્ર એકાઉન્ટ છે:",
  A2="અમારા નામનો ઉપયોગ કરતું બીજું કોઈ પણ એકાઉન્ટ અમારું નથી. આ પેજ પ્લેટફોર્મ પરથી પૈસા કમાઈ શકે છે; તે ફક્ત પ્રોજેક્ટના ખર્ચ માટે વપરાય છે, જેમ કે હાર્ડવેર, સર્વર અને ઇન્ટરનેટ સેવાઓ. અમે હાલમાં ખુલ્લાં દાન સ્વીકારતા નથી."),
"ha": dict(L="Babban abin da muka fi mai da hankali a kai shi ne manhajar Littafi Mai Tsarki don kowa, amma mun yi ƙoƙari na musamman don ta isa cikin aminci zuwa sassan duniya inda ya fi wuya a mallaki Littafi Mai Tsarki.",
  G="Ba ma karɓar gudummawa a bayyane a halin yanzu.", H="Asusunmu.", A1="Bible Speed Reader yana kan Facebook, Instagram, X, YouTube, TikTok da Acts Social. Waɗannan ne kaɗai asusunmu:",
  A2="Duk wani asusu da ke amfani da sunanmu ba namu ba ne. Waɗannan shafuka na iya samun kuɗi daga dandamalin; ana amfani da shi ne kawai don tallafa wa aikin, kamar na’urori, sabobin kwamfuta da ayyukan intanet. Ba ma karɓar gudummawa a bayyane a halin yanzu."),
"hi": dict(L="हमारा पहला ध्यान सबके लिए एक बाइबल ऐप है, लेकिन हमने विशेष प्रयास किया है कि यह दुनिया के उन हिस्सों तक अधिक सुरक्षित रूप से पहुँचे जहाँ बाइबल रखना सबसे कठिन है।",
  G="हम इस समय खुले दान स्वीकार नहीं कर रहे हैं।", H="हमारे खाते।", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok और Acts Social पर है। ये ही हमारे एकमात्र खाते हैं:",
  A2="हमारे नाम का उपयोग करने वाला कोई भी दूसरा खाता हमारा नहीं है। ये पेज प्लेटफ़ॉर्म से पैसा कमा सकते हैं; वह केवल परियोजना के खर्च में लगता है, जैसे हार्डवेयर, सर्वर और इंटरनेट सेवाएँ। हम इस समय खुले दान स्वीकार नहीं कर रहे हैं।"),
"hr": dict(L="Naš je prvi cilj biblijska aplikacija za svakoga, ali posebno smo se potrudili da sigurnije stigne do onih dijelova svijeta gdje je Bibliju najteže posjedovati.",
  G="Trenutačno ne primamo javne donacije.", H="Naši računi.", A1="Bible Speed Reader je na Facebooku, Instagramu, X-u, YouTubeu, TikToku i Acts Socialu. Ovo su naši jedini računi:",
  A2="Nijedan drugi račun koji koristi naše ime nije naš. Ove stranice mogu zarađivati novac od platformi; on služi samo za financiranje projekta, primjerice za opremu, poslužitelje i internetske usluge. Trenutačno ne primamo javne donacije."),
"ht": dict(L="Premye objektif nou se yon aplikasyon Bib pou tout moun, men nou fè yon efò espesyal pou li rive pi an sekirite nan pati nan mond lan kote li pi difisil pou gen yon Bib.",
  G="Pou kounye a nou pa aksepte don piblik.", H="Kont nou yo.", A1="Bible Speed Reader sou Facebook, Instagram, X, YouTube, TikTok ak Acts Social. Se sèl kont sa yo ki pou nou:",
  A2="Nenpòt lòt kont ki itilize non nou se pa pou nou. Paj sa yo ka fè lajan sou platfòm yo; lajan sa a sèvi sèlman pou finanse pwojè a, tankou materyèl, sèvè ak sèvis entènèt. Pou kounye a nou pa aksepte don piblik."),
"hu": dict(L="Elsődleges célunk egy bibliaalkalmazás mindenki számára, de külön erőfeszítést tettünk azért, hogy biztonságosabban eljusson a világ azon részeire, ahol a legnehezebb Bibliát birtokolni.",
  G="Jelenleg nem fogadunk el nyilvános adományokat.", H="Fiókjaink.", A1="A Bible Speed Reader megtalálható a Facebookon, az Instagramon, az X-en, a YouTube-on, a TikTokon és az Acts Socialon. Ezek az egyetlen fiókjaink:",
  A2="Minden más, a nevünket használó fiók nem a miénk. Ezek az oldalak pénzt kereshetnek a platformokon; ez kizárólag a projekt finanszírozására megy, például hardverre, szerverekre és internetes szolgáltatásokra. Jelenleg nem fogadunk el nyilvános adományokat."),
"id": dict(L="Fokus pertama kami adalah aplikasi Alkitab untuk semua orang, tetapi kami telah berupaya khusus agar aplikasi ini dapat menjangkau dengan lebih aman bagian-bagian dunia yang paling sulit untuk memiliki Alkitab.",
  G="Saat ini kami tidak menerima donasi terbuka.", H="Akun kami.", A1="Bible Speed Reader ada di Facebook, Instagram, X, YouTube, TikTok, dan Acts Social. Hanya inilah akun kami:",
  A2="Akun lain mana pun yang memakai nama kami bukan milik kami. Halaman-halaman ini mungkin menghasilkan uang dari platform tersebut; uang itu hanya dipakai untuk mendanai proyek, seperti perangkat keras, server, dan layanan internet. Saat ini kami tidak menerima donasi terbuka."),
"ig": dict(L="Ihe mbụ anyị lekwasịrị anya bụ ngwa Baịbụl maka onye ọ bụla, mana anyị gbalịrị nke ukwuu ka ọ ruo n’ụzọ dị nchebe karịa n’akụkụ ụwa ebe ọ kacha sie ike inwe Baịbụl.",
  G="Anyị anaghị anabata onyinye ọha n’oge a.", H="Akaụntụ anyị.", A1="Bible Speed Reader dị na Facebook, Instagram, X, YouTube, TikTok na Acts Social. Ndị a bụ naanị akaụntụ anyị:",
  A2="Akaụntụ ọ bụla ọzọ na-eji aha anyị abụghị nke anyị. Ibe ndị a nwere ike inweta ego site na nyiwe ndị ahụ; a na-eji ya naanị kwado ọrụ a, dịka ngwaike, sava na ọrụ ịntanetị. Anyị anaghị anabata onyinye ọha n’oge a."),
"it": dict(L="Il nostro primo obiettivo è un’app biblica per tutti, ma ci siamo impegnati in modo particolare perché raggiunga in modo più sicuro le parti del mondo dove è più difficile possedere una Bibbia.",
  G="Al momento non accettiamo donazioni pubbliche.", H="I nostri account.", A1="Bible Speed Reader è su Facebook, Instagram, X, YouTube, TikTok e Acts Social. Questi sono i nostri unici account:",
  A2="Qualsiasi altro account che usa il nostro nome non è nostro. Queste pagine possono guadagnare denaro dalle piattaforme; serve solo a finanziare il progetto, per esempio hardware, server e servizi internet. Al momento non accettiamo donazioni pubbliche."),
"ja": dict(L="私たちの第一の目標はすべての人のための聖書アプリですが、聖書を持つことが最も難しい地域に、より安全に届くよう特に力を注いできました。",
  G="現在、一般からの寄付は受け付けていません。", H="私たちのアカウント。", A1="Bible Speed ReaderはFacebook、Instagram、X、YouTube、TikTok、Acts Socialにあります。私たちのアカウントはこれらだけです：",
  A2="私たちの名前を使うほかのアカウントは、私たちのものではありません。これらのページはプラットフォームから収益を得ることがありますが、その収益はハードウェア、サーバー、インターネットサービスなど、プロジェクトの資金にのみ使われます。現在、一般からの寄付は受け付けていません。"),
"kn": dict(L="ನಮ್ಮ ಮೊದಲ ಗಮನ ಎಲ್ಲರಿಗಾಗಿ ಒಂದು ಬೈಬಲ್ ಆ್ಯಪ್, ಆದರೆ ಬೈಬಲ್ ಹೊಂದುವುದು ಅತ್ಯಂತ ಕಷ್ಟವಿರುವ ಪ್ರಪಂಚದ ಭಾಗಗಳಿಗೆ ಅದು ಹೆಚ್ಚು ಸುರಕ್ಷಿತವಾಗಿ ತಲುಪುವಂತೆ ನಾವು ವಿಶೇಷ ಪ್ರಯತ್ನ ಮಾಡಿದ್ದೇವೆ.",
  G="ಈಗ ನಾವು ಸಾರ್ವಜನಿಕ ದೇಣಿಗೆಗಳನ್ನು ಸ್ವೀಕರಿಸುತ್ತಿಲ್ಲ.", H="ನಮ್ಮ ಖಾತೆಗಳು.", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok ಮತ್ತು Acts Social ನಲ್ಲಿ ಇದೆ. ಇವೇ ನಮ್ಮ ಏಕೈಕ ಖಾತೆಗಳು:",
  A2="ನಮ್ಮ ಹೆಸರನ್ನು ಬಳಸುವ ಬೇರೆ ಯಾವುದೇ ಖಾತೆ ನಮ್ಮದಲ್ಲ. ಈ ಪುಟಗಳು ವೇದಿಕೆಗಳಿಂದ ಹಣ ಗಳಿಸಬಹುದು; ಅದನ್ನು ಹಾರ್ಡ್‌ವೇರ್, ಸರ್ವರ್‌ಗಳು ಮತ್ತು ಇಂಟರ್ನೆಟ್ ಸೇವೆಗಳಂತಹ ಯೋಜನೆಯ ವೆಚ್ಚಗಳಿಗೆ ಮಾತ್ರ ಬಳಸಲಾಗುತ್ತದೆ. ಈಗ ನಾವು ಸಾರ್ವಜನಿಕ ದೇಣಿಗೆಗಳನ್ನು ಸ್ವೀಕರಿಸುತ್ತಿಲ್ಲ."),
"ko": dict(L="우리의 첫째 목표는 모든 사람을 위한 성경 앱이지만, 성경을 가지기가 가장 어려운 지역에 더 안전하게 닿을 수 있도록 특별히 힘써 왔습니다.",
  G="현재 공개 후원금은 받지 않습니다.", H="우리의 계정.", A1="Bible Speed Reader는 Facebook, Instagram, X, YouTube, TikTok, Acts Social에 있습니다. 우리의 계정은 이것뿐입니다:",
  A2="우리 이름을 사용하는 다른 계정은 우리 것이 아닙니다. 이 페이지들은 플랫폼에서 수익을 얻을 수 있으며, 그 수익은 하드웨어, 서버, 인터넷 서비스 등 프로젝트 비용에만 쓰입니다. 현재 공개 후원금은 받지 않습니다."),
"ml": dict(L="എല്ലാവർക്കുമുള്ള ഒരു ബൈബിൾ ആപ്പാണ് ഞങ്ങളുടെ ആദ്യ ലക്ഷ്യം, എന്നാൽ ബൈബിൾ സ്വന്തമാക്കാൻ ഏറ്റവും പ്രയാസമുള്ള ലോകഭാഗങ്ങളിൽ അത് കൂടുതൽ സുരക്ഷിതമായി എത്താൻ ഞങ്ങൾ പ്രത്യേക ശ്രമം നടത്തിയിട്ടുണ്ട്.",
  G="ഇപ്പോൾ ഞങ്ങൾ പൊതു സംഭാവനകൾ സ്വീകരിക്കുന്നില്ല.", H="ഞങ്ങളുടെ അക്കൗണ്ടുകൾ.", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok, Acts Social എന്നിവയിലുണ്ട്. ഇവ മാത്രമാണ് ഞങ്ങളുടെ അക്കൗണ്ടുകൾ:",
  A2="ഞങ്ങളുടെ പേര് ഉപയോഗിക്കുന്ന മറ്റേതൊരു അക്കൗണ്ടും ഞങ്ങളുടേതല്ല. ഈ പേജുകൾക്ക് പ്ലാറ്റ്ഫോമുകളിൽ നിന്ന് പണം ലഭിച്ചേക്കാം; അത് ഹാർഡ്‌വെയർ, സെർവറുകൾ, ഇന്റർനെറ്റ് സേവനങ്ങൾ തുടങ്ങിയ പദ്ധതിച്ചെലവുകൾക്ക് മാത്രമാണ് ഉപയോഗിക്കുന്നത്. ഇപ്പോൾ ഞങ്ങൾ പൊതു സംഭാവനകൾ സ്വീകരിക്കുന്നില്ല."),
"mr": dict(L="सर्वांसाठी एक बायबल ॲप हे आमचे पहिले लक्ष्य आहे, पण जिथे बायबल बाळगणे सर्वात कठीण आहे अशा जगाच्या भागांपर्यंत ते अधिक सुरक्षितपणे पोहोचावे यासाठी आम्ही विशेष प्रयत्न केले आहेत.",
  G="आम्ही सध्या खुल्या देणग्या स्वीकारत नाही.", H="आमची खाती.", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok आणि Acts Social वर आहे. हीच आमची एकमेव खाती आहेत:",
  A2="आमचे नाव वापरणारे इतर कोणतेही खाते आमचे नाही. ही पेजेस प्लॅटफॉर्मवरून पैसे कमवू शकतात; ते फक्त प्रकल्पाच्या खर्चासाठी वापरले जातात, जसे हार्डवेअर, सर्व्हर आणि इंटरनेट सेवा. आम्ही सध्या खुल्या देणग्या स्वीकारत नाही."),
"my": dict(L="ကျွန်ုပ်တို့၏ ပထမဦးစားပေးမှာ လူတိုင်းအတွက် သမ္မာကျမ်းစာ အက်ပ်ဖြစ်သော်လည်း သမ္မာကျမ်းစာ ပိုင်ဆိုင်ရန် အခက်ခဲဆုံးသော ကမ္ဘာ့နေရာများသို့ ပိုမိုဘေးကင်းစွာ ရောက်ရှိစေရန် အထူးကြိုးစားထားပါသည်။",
  G="ယခုအချိန်တွင် အများပြည်သူ အလှူငွေကို မလက်ခံပါ။", H="ကျွန်ုပ်တို့၏ အကောင့်များ။", A1="Bible Speed Reader သည် Facebook၊ Instagram၊ X၊ YouTube၊ TikTok နှင့် Acts Social တွင် ရှိပါသည်။ ဤအကောင့်များသာ ကျွန်ုပ်တို့၏ အကောင့်များ ဖြစ်ပါသည်-",
  A2="ကျွန်ုပ်တို့၏ အမည်ကို သုံးသော အခြားအကောင့်မှန်သမျှ ကျွန်ုပ်တို့၏ အကောင့် မဟုတ်ပါ။ ဤစာမျက်နှာများသည် ပလက်ဖောင်းများမှ ငွေရနိုင်ပြီး ထိုငွေကို ဟာ့ဒ်ဝဲ၊ ဆာဗာများနှင့် အင်တာနက်ဝန်ဆောင်မှုများကဲ့သို့ စီမံကိန်းအတွက်သာ အသုံးပြုပါသည်။ ယခုအချိန်တွင် အများပြည်သူ အလှူငွေကို မလက်ခံပါ။"),
"ne": dict(L="हाम्रो पहिलो ध्यान सबैका लागि एउटा बाइबल एप हो, तर बाइबल राख्न सबैभन्दा गाह्रो हुने संसारका भागहरूमा यो अझ सुरक्षित रूपमा पुगोस् भनेर हामीले विशेष प्रयास गरेका छौँ।",
  G="हामी अहिले खुला दान स्वीकार गर्दैनौँ।", H="हाम्रा खाताहरू।", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok र Acts Social मा छ। यी नै हाम्रा एकमात्र खाताहरू हुन्:",
  A2="हाम्रो नाम प्रयोग गर्ने अरू कुनै पनि खाता हाम्रो होइन। यी पेजहरूले प्लेटफर्मबाट पैसा कमाउन सक्छन्; त्यो पैसा हार्डवेयर, सर्भर र इन्टरनेट सेवाजस्ता परियोजनाका खर्चमा मात्र प्रयोग हुन्छ। हामी अहिले खुला दान स्वीकार गर्दैनौँ।"),
"nl": dict(L="Onze eerste focus is een Bijbel-app voor iedereen, maar we hebben ons extra ingespannen om ervoor te zorgen dat hij veiliger de delen van de wereld bereikt waar het het moeilijkst is om een Bijbel te bezitten.",
  G="We nemen op dit moment geen openbare donaties aan.", H="Onze accounts.", A1="Bible Speed Reader is te vinden op Facebook, Instagram, X, YouTube, TikTok en Acts Social. Dit zijn onze enige accounts:",
  A2="Elk ander account dat onze naam gebruikt, is niet van ons. Deze pagina’s kunnen geld verdienen via de platforms; dat gaat alleen naar de financiering van het project, zoals hardware, servers en internetdiensten. We nemen op dit moment geen openbare donaties aan."),
"or": dict(L="ସମସ୍ତଙ୍କ ପାଇଁ ଏକ ବାଇବଲ୍ ଆପ୍ ଆମର ପ୍ରଥମ ଲକ୍ଷ୍ୟ, କିନ୍ତୁ ଯେଉଁଠି ବାଇବଲ୍ ରଖିବା ସବୁଠାରୁ କଷ୍ଟକର ସେହି ପୃଥିବୀର ଅଞ୍ଚଳଗୁଡ଼ିକରେ ଏହା ଅଧିକ ସୁରକ୍ଷିତ ଭାବେ ପହଞ୍ଚୁ ବୋଲି ଆମେ ବିଶେଷ ଚେଷ୍ଟା କରିଛୁ।",
  G="ଆମେ ବର୍ତ୍ତମାନ ସାଧାରଣ ଦାନ ଗ୍ରହଣ କରୁ ନାହିଁ।", H="ଆମର ଆକାଉଣ୍ଟ।", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok ଓ Acts Socialରେ ଅଛି। କେବଳ ଏଗୁଡ଼ିକ ହିଁ ଆମର ଆକାଉଣ୍ଟ:",
  A2="ଆମ ନାମ ବ୍ୟବହାର କରୁଥିବା ଅନ୍ୟ କୌଣସି ଆକାଉଣ୍ଟ ଆମର ନୁହେଁ। ଏହି ପେଜଗୁଡ଼ିକ ପ୍ଲାଟଫର୍ମରୁ ଟଙ୍କା ରୋଜଗାର କରିପାରେ; ତାହା କେବଳ ହାର୍ଡୱେର୍, ସର୍ଭର ଓ ଇଣ୍ଟରନେଟ୍ ସେବା ଭଳି ପ୍ରକଳ୍ପର ଖର୍ଚ୍ଚରେ ବ୍ୟବହାର ହୁଏ। ଆମେ ବର୍ତ୍ତମାନ ସାଧାରଣ ଦାନ ଗ୍ରହଣ କରୁ ନାହିଁ।"),
"pa": dict(L="ਸਾਡਾ ਪਹਿਲਾ ਧਿਆਨ ਸਭ ਲਈ ਇੱਕ ਬਾਈਬਲ ਐਪ ਹੈ, ਪਰ ਅਸੀਂ ਖਾਸ ਕੋਸ਼ਿਸ਼ ਕੀਤੀ ਹੈ ਕਿ ਇਹ ਦੁਨੀਆ ਦੇ ਉਨ੍ਹਾਂ ਹਿੱਸਿਆਂ ਤੱਕ ਵਧੇਰੇ ਸੁਰੱਖਿਅਤ ਢੰਗ ਨਾਲ ਪਹੁੰਚੇ ਜਿੱਥੇ ਬਾਈਬਲ ਰੱਖਣਾ ਸਭ ਤੋਂ ਔਖਾ ਹੈ।",
  G="ਅਸੀਂ ਇਸ ਵੇਲੇ ਖੁੱਲ੍ਹੇ ਦਾਨ ਸਵੀਕਾਰ ਨਹੀਂ ਕਰਦੇ।", H="ਸਾਡੇ ਖਾਤੇ।", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok ਅਤੇ Acts Social ਉੱਤੇ ਹੈ। ਇਹੀ ਸਾਡੇ ਇੱਕੋ-ਇੱਕ ਖਾਤੇ ਹਨ:",
  A2="ਸਾਡਾ ਨਾਮ ਵਰਤਣ ਵਾਲਾ ਕੋਈ ਵੀ ਹੋਰ ਖਾਤਾ ਸਾਡਾ ਨਹੀਂ ਹੈ। ਇਹ ਪੇਜ ਪਲੇਟਫਾਰਮਾਂ ਤੋਂ ਪੈਸੇ ਕਮਾ ਸਕਦੇ ਹਨ; ਉਹ ਸਿਰਫ਼ ਪ੍ਰੋਜੈਕਟ ਦੇ ਖਰਚਿਆਂ ਲਈ ਵਰਤੇ ਜਾਂਦੇ ਹਨ, ਜਿਵੇਂ ਹਾਰਡਵੇਅਰ, ਸਰਵਰ ਅਤੇ ਇੰਟਰਨੈੱਟ ਸੇਵਾਵਾਂ। ਅਸੀਂ ਇਸ ਵੇਲੇ ਖੁੱਲ੍ਹੇ ਦਾਨ ਸਵੀਕਾਰ ਨਹੀਂ ਕਰਦੇ।"),
"pl": dict(L="Naszym pierwszym celem jest aplikacja biblijna dla każdego, ale szczególnie zadbaliśmy o to, by bezpieczniej docierała do tych części świata, gdzie najtrudniej jest mieć Biblię.",
  G="Obecnie nie przyjmujemy otwartych darowizn.", H="Nasze konta.", A1="Bible Speed Reader jest na Facebooku, Instagramie, X, YouTube, TikToku i Acts Social. To nasze jedyne konta:",
  A2="Żadne inne konto używające naszej nazwy nie jest nasze. Te strony mogą zarabiać pieniądze na platformach; służą one wyłącznie finansowaniu projektu, na przykład sprzętu, serwerów i usług internetowych. Obecnie nie przyjmujemy otwartych darowizn."),
"pt": dict(L="Nosso primeiro foco é um aplicativo da Bíblia para todos, mas fizemos um esforço especial para que ele chegue com mais segurança às partes do mundo onde é mais difícil ter uma Bíblia.",
  G="No momento não aceitamos doações abertas.", H="Nossas contas.", A1="O Bible Speed Reader está no Facebook, Instagram, X, YouTube, TikTok e Acts Social. Estas são as nossas únicas contas:",
  A2="Qualquer outra conta que use o nosso nome não é nossa. Estas páginas podem ganhar dinheiro com as plataformas; ele é usado apenas para financiar o projeto, como equipamentos, servidores e serviços de internet. No momento não aceitamos doações abertas."),
"ru": dict(L="Наша первая цель — библейское приложение для всех, но мы приложили особые усилия, чтобы оно безопаснее доходило до тех уголков мира, где иметь Библию труднее всего.",
  G="Сейчас мы не принимаем открытые пожертвования.", H="Наши аккаунты.", A1="Bible Speed Reader есть в Facebook, Instagram, X, YouTube, TikTok и Acts Social. Это наши единственные аккаунты:",
  A2="Любой другой аккаунт, использующий наше имя, нам не принадлежит. Эти страницы могут зарабатывать деньги на платформах; они идут только на нужды проекта, например на оборудование, серверы и интернет-услуги. Сейчас мы не принимаем открытые пожертвования."),
"sk": dict(L="Naším prvým cieľom je biblická aplikácia pre každého, ale vynaložili sme osobitné úsilie, aby sa bezpečnejšie dostala do tých častí sveta, kde je najťažšie vlastniť Bibliu.",
  G="V súčasnosti neprijímame verejné dary.", H="Naše účty.", A1="Bible Speed Reader nájdete na Facebooku, Instagrame, X, YouTube, TikToku a Acts Social. Toto sú naše jediné účty:",
  A2="Žiadny iný účet, ktorý používa naše meno, nie je náš. Tieto stránky môžu zarábať peniaze z platforiem; idú iba na financovanie projektu, napríklad na hardvér, servery a internetové služby. V súčasnosti neprijímame verejné dary."),
"so": dict(L="Diiradayada koowaad waa barnaamij Kitaabka Quduuska ah oo qof kasta loogu talagalay, laakiin dadaal gaar ah ayaannu u galnay si uu si ammaan ah ugu gaaro qaybaha adduunka ee ay ugu adag tahay in la haysto Kitaabka Quduuska ah.",
  G="Hadda ma aqbalno deeqo furan.", H="Akoonnadayada.", A1="Bible Speed Reader wuxuu ku jiraa Facebook, Instagram, X, YouTube, TikTok iyo Acts Social. Kuwani waa akoonnadayada keliya:",
  A2="Akoon kasta oo kale oo isticmaala magacayaga ma aha kayaga. Boggagan waxay lacag ka heli karaan madalaha; lacagtaas waxaa loo isticmaalaa oo keliya maalgelinta mashruuca, sida qalabka, server-yada iyo adeegyada internetka. Hadda ma aqbalno deeqo furan."),
"sr": dict(L="Наш први циљ је библијска апликација за свакога, али смо уложили посебан труд да безбедније стигне до оних делова света где је најтеже поседовати Библију.",
  G="Тренутно не примамо јавне донације.", H="Наши налози.", A1="Bible Speed Reader је на Facebook-у, Instagram-у, X-у, YouTube-у, TikTok-у и Acts Social-у. Ово су наши једини налози:",
  A2="Ниједан други налог који користи наше име није наш. Ове странице могу да зарађују новац од платформи; он служи само за финансирање пројекта, на пример за опрему, сервере и интернет услуге. Тренутно не примамо јавне донације."),
"sv": dict(L="Vårt främsta fokus är en bibelapp för alla, men vi har lagt särskild möda på att den säkrare ska nå de delar av världen där det är svårast att äga en bibel.",
  G="Vi tar för närvarande inte emot öppna gåvor.", H="Våra konton.", A1="Bible Speed Reader finns på Facebook, Instagram, X, YouTube, TikTok och Acts Social. Det här är våra enda konton:",
  A2="Alla andra konton som använder vårt namn är inte våra. Dessa sidor kan tjäna pengar från plattformarna; pengarna går bara till att finansiera projektet, till exempel hårdvara, servrar och internettjänster. Vi tar för närvarande inte emot öppna gåvor."),
"sw": dict(L="Lengo letu la kwanza ni programu ya Biblia kwa kila mtu, lakini tumefanya juhudi za pekee ili ifike kwa usalama zaidi sehemu za dunia ambako ni vigumu zaidi kuwa na Biblia.",
  G="Kwa sasa hatupokei michango ya wazi.", H="Akaunti zetu.", A1="Bible Speed Reader iko kwenye Facebook, Instagram, X, YouTube, TikTok na Acts Social. Hizi ndizo akaunti zetu pekee:",
  A2="Akaunti nyingine yoyote inayotumia jina letu si yetu. Kurasa hizi zinaweza kupata pesa kutoka kwa majukwaa hayo; pesa hizo hutumika tu kufadhili mradi, kama vile vifaa, seva na huduma za intaneti. Kwa sasa hatupokei michango ya wazi."),
"ta": dict(L="எல்லாருக்குமான ஒரு வேதாகமச் செயலியே எங்கள் முதல் நோக்கம், ஆனால் வேதாகமத்தை வைத்திருப்பது மிகக் கடினமான உலகப் பகுதிகளை அது மேலும் பாதுகாப்பாகச் சென்றடைய நாங்கள் சிறப்பு முயற்சி எடுத்துள்ளோம்.",
  G="தற்போது நாங்கள் பொது நன்கொடைகளை ஏற்றுக்கொள்வதில்லை.", H="எங்கள் கணக்குகள்.", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok, Acts Social ஆகியவற்றில் உள்ளது. இவை மட்டுமே எங்கள் கணக்குகள்:",
  A2="எங்கள் பெயரைப் பயன்படுத்தும் வேறு எந்தக் கணக்கும் எங்களுடையது அல்ல. இந்தப் பக்கங்கள் தளங்களிலிருந்து பணம் ஈட்டக்கூடும்; அது வன்பொருள், சர்வர்கள், இணைய சேவைகள் போன்ற திட்டச் செலவுகளுக்கு மட்டுமே பயன்படுத்தப்படுகிறது. தற்போது நாங்கள் பொது நன்கொடைகளை ஏற்றுக்கொள்வதில்லை."),
"te": dict(L="అందరి కోసం ఒక బైబిల్ యాప్ మా మొదటి లక్ష్యం, కానీ బైబిల్ కలిగి ఉండటం అత్యంత కష్టమైన ప్రపంచ ప్రాంతాలకు అది మరింత సురక్షితంగా చేరేలా మేము ప్రత్యేక కృషి చేశాము.",
  G="ప్రస్తుతం మేము బహిరంగ విరాళాలు స్వీకరించడం లేదు.", H="మా ఖాతాలు.", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok, Acts Social లలో ఉంది. ఇవే మా ఏకైక ఖాతాలు:",
  A2="మా పేరును ఉపయోగించే మరే ఇతర ఖాతా మాది కాదు. ఈ పేజీలు ప్లాట్‌ఫారమ్‌ల నుండి డబ్బు సంపాదించవచ్చు; అది హార్డ్‌వేర్, సర్వర్లు, ఇంటర్నెట్ సేవలు వంటి ప్రాజెక్ట్ ఖర్చులకు మాత్రమే ఉపయోగించబడుతుంది. ప్రస్తుతం మేము బహిరంగ విరాళాలు స్వీకరించడం లేదు."),
"th": dict(L="เป้าหมายแรกของเราคือแอปพระคัมภีร์สำหรับทุกคน แต่เราได้ทุ่มเทเป็นพิเศษเพื่อให้แอปเข้าถึงส่วนต่างๆ ของโลกที่การมีพระคัมภีร์ยากที่สุดได้อย่างปลอดภัยยิ่งขึ้น",
  G="ขณะนี้เราไม่รับเงินบริจาคทั่วไป", H="บัญชีของเรา", A1="Bible Speed Reader อยู่บน Facebook, Instagram, X, YouTube, TikTok และ Acts Social บัญชีเหล่านี้เป็นบัญชีเดียวของเรา:",
  A2="บัญชีอื่นใดที่ใช้ชื่อของเราไม่ใช่ของเรา เพจเหล่านี้อาจมีรายได้จากแพลตฟอร์ม ซึ่งจะใช้เพื่อสนับสนุนโครงการเท่านั้น เช่น ฮาร์ดแวร์ เซิร์ฟเวอร์ และบริการอินเทอร์เน็ต ขณะนี้เราไม่รับเงินบริจาคทั่วไป",
  OLD="เราเริ่มจากที่ที่เข้าถึงได้ยากที่สุด"),
"tl": dict(L="Ang una naming pokus ay isang Bible app para sa lahat, pero naglaan kami ng natatanging pagsisikap para mas ligtas itong makarating sa mga bahagi ng mundo kung saan pinakamahirap magkaroon ng Bibliya.",
  G="Sa ngayon ay hindi kami tumatanggap ng bukas na donasyon.", H="Ang aming mga account.", A1="Nasa Facebook, Instagram, X, YouTube, TikTok at Acts Social ang Bible Speed Reader. Ito lang ang aming mga account:",
  A2="Hindi sa amin ang anumang ibang account na gumagamit ng aming pangalan. Maaaring kumita ng pera ang mga page na ito mula sa mga platform; ginagamit lang ito para pondohan ang proyekto, gaya ng hardware, mga server at serbisyo sa internet. Sa ngayon ay hindi kami tumatanggap ng bukas na donasyon."),
"tr": dict(L="İlk odağımız herkes için bir Kutsal Kitap uygulaması, ancak Kutsal Kitap'a sahip olmanın en zor olduğu dünya bölgelerine daha güvenli ulaşması için özel çaba gösterdik.",
  G="Şu anda açık bağış kabul etmiyoruz.", H="Hesaplarımız.", A1="Bible Speed Reader Facebook, Instagram, X, YouTube, TikTok ve Acts Social'da. Bunlar bizim tek hesaplarımız:",
  A2="Adımızı kullanan başka hiçbir hesap bize ait değildir. Bu sayfalar platformlardan para kazanabilir; bu para yalnızca projeyi finanse etmek için, örneğin donanım, sunucular ve internet hizmetleri için kullanılır. Şu anda açık bağış kabul etmiyoruz."),
"uk": dict(L="Наша перша мета — біблійний застосунок для всіх, але ми доклали особливих зусиль, щоб він безпечніше доходив до тих куточків світу, де мати Біблію найважче.",
  G="Зараз ми не приймаємо відкритих пожертв.", H="Наші акаунти.", A1="Bible Speed Reader є у Facebook, Instagram, X, YouTube, TikTok та Acts Social. Це наші єдині акаунти:",
  A2="Будь-який інший акаунт, що використовує нашу назву, нам не належить. Ці сторінки можуть заробляти гроші на платформах; вони йдуть лише на фінансування проєкту, наприклад на обладнання, сервери та інтернет-послуги. Зараз ми не приймаємо відкритих пожертв."),
"ur": dict(L="ہماری پہلی توجہ سب کے لیے ایک بائبل ایپ ہے، لیکن ہم نے خاص کوشش کی ہے کہ یہ دنیا کے اُن حصوں تک زیادہ محفوظ طریقے سے پہنچے جہاں بائبل رکھنا سب سے مشکل ہے۔",
  G="ہم اس وقت کھلے عطیات قبول نہیں کر رہے۔", H="ہمارے اکاؤنٹس۔", A1="Bible Speed Reader Facebook، Instagram، X، YouTube، TikTok اور Acts Social پر موجود ہے۔ یہی ہمارے واحد اکاؤنٹس ہیں:",
  A2="ہمارا نام استعمال کرنے والا کوئی بھی دوسرا اکاؤنٹ ہمارا نہیں ہے۔ یہ صفحات پلیٹ فارمز سے رقم کما سکتے ہیں؛ یہ رقم صرف منصوبے کے اخراجات کے لیے استعمال ہوتی ہے، جیسے ہارڈ ویئر، سرورز اور انٹرنیٹ سروسز۔ ہم اس وقت کھلے عطیات قبول نہیں کر رہے۔"),
"vi": dict(L="Trọng tâm đầu tiên của chúng tôi là một ứng dụng Kinh Thánh cho mọi người, nhưng chúng tôi đã đặc biệt nỗ lực để ứng dụng đến được một cách an toàn hơn với những nơi trên thế giới khó có một cuốn Kinh Thánh nhất.",
  G="Hiện tại chúng tôi không nhận quyên góp công khai.", H="Các tài khoản của chúng tôi.", A1="Bible Speed Reader có trên Facebook, Instagram, X, YouTube, TikTok và Acts Social. Đây là những tài khoản duy nhất của chúng tôi:",
  A2="Bất kỳ tài khoản nào khác dùng tên chúng tôi đều không phải của chúng tôi. Các trang này có thể kiếm tiền từ các nền tảng; số tiền đó chỉ dùng để tài trợ cho dự án, chẳng hạn phần cứng, máy chủ và dịch vụ internet. Hiện tại chúng tôi không nhận quyên góp công khai."),
"yo": dict(L="Àfojúsùn wa àkọ́kọ́ ni ohun èlò Bíbélì fún gbogbo ènìyàn, ṣùgbọ́n a ti sa ipá pàtàkì kí ó lè dé àwọn apá ayé tí ó ti ṣòro jù láti ní Bíbélì ní ọ̀nà tí ó láàbò jù.",
  G="A kò gba ọrẹ gbangba ní àkókò yìí.", H="Àwọn àkáǹtì wa.", A1="Bible Speed Reader wà lórí Facebook, Instagram, X, YouTube, TikTok àti Acts Social. Àwọn wọ̀nyí nìkan ni àkáǹtì wa:",
  A2="Àkáǹtì mìíràn èyíkéyìí tí ó ń lo orúkọ wa kì í ṣe tiwa. Àwọn ojú-ìwé wọ̀nyí lè rí owó láti ọ̀dọ̀ àwọn pèpéle náà; a ń lò ó fún iṣẹ́ àkànṣe yìí nìkan, bí ohun èlò kọ̀ǹpútà, sáfà àti iṣẹ́ íntánẹ́ẹ̀tì. A kò gba ọrẹ gbangba ní àkókò yìí."),
"zh": dict(L="我们的首要目标是一款为所有人而做的圣经应用，但我们特别努力，让它能更安全地到达世界上最难拥有一本圣经的地方。",
  G="我们目前不接受公开捐款。", H="我们的账号。", A1="Bible Speed Reader 在 Facebook、Instagram、X、YouTube、TikTok 和 Acts Social 上。这些是我们仅有的账号：",
  A2="任何其他使用我们名字的账号都不是我们的。这些页面可能会从平台获得收入；这些收入只用于资助本项目，例如硬件、服务器和互联网服务。我们目前不接受公开捐款。"),
}

LEAD = re.compile(r'(<p class="lead">)([^<]*)(</p>)')
# The mission line has two sentences; the second starts after the first sentence's full stop.
FIRST_END = re.compile(r"^.*?(?:[.!?](?=\s)|[।။۔](?=\s)|[。．])\s*", re.S)
GIVING = re.compile(r'(<h2 id="giving">[^\n]*\n<p>)[^<]*<strong>[^<]*</strong>')


def accounts_box(t):
    rows = "\n".join(
        f'<li>{name}: <a href="{url}" rel="noopener noreferrer">{shown}</a></li>' if url else f"<li>{name}: {shown}</li>"
        for name, url, shown in LINKS)
    return (f'<div class="note" id="accounts">\n<p><strong>{t["H"]}</strong> {t["A1"]}</p>\n'
            f'<ul dir="ltr">\n{rows}\n</ul>\n<p>{t["A2"]}</p>\n</div>\n')


def apply(lang, t):
    path = os.path.join(PAGES, "mission.html" if lang == "en" else os.path.join(lang, "mission.html"))
    s = open(path, encoding="utf-8").read()
    orig = s
    m = LEAD.search(s)
    if t["L"] not in m.group(2):
        text = m.group(2)
        if "OLD" in t:
            assert text.count(t["OLD"]) == 1, (lang, "old lead")
            new = text.replace(t["OLD"], t["L"])
        else:
            f = FIRST_END.match(text)
            assert f and f.end() < len(text), (lang, "lead split")
            new = text[:f.end()] + t["L"]
        s = s[:m.start(2)] + new + s[m.end(2):]
    if t["G"] and t["G"] not in s:
        s, n = GIVING.subn(lambda g: g.group(1) + f"<strong>{t['G']}</strong>", s, count=1)
        assert n == 1, (lang, "giving")
    if 'id="accounts"' not in s:
        i = s.index('id="scams"')
        j = s.index("</div>\n", i) + len("</div>\n")
        s = s[:j] + accounts_box(t) + s[j:]
    if s != orig:
        open(path, "w", encoding="utf-8").write(s)
    return s != orig


langs = sorted(d for d in os.listdir(PAGES) if os.path.isdir(os.path.join(PAGES, d)) and os.path.isfile(os.path.join(PAGES, d, "mission.html")))
missing = [l for l in langs if l not in T]
if missing:
    sys.exit(f"no wording for: {' '.join(missing)}")
changed = [l for l in ["en"] + langs if apply(l, T[l])]
print(f"{len(changed)} mission pages changed: {' '.join(changed)}")
