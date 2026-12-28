"""The sentences Momo's own model learns from: made here, from patterns and word lists.
Nothing of anybody's is in them. (a|b|) picks one; {X} is a slot; <I:..> marks what it must find."""
import random, re
R = random

def pick(s):
    # innermost (a|b) first
    while True:
        m = re.search(r'\(([^()]*)\)', s)
        if not m: return re.sub(r'\s+', ' ', s).strip()
        s = s[:m.start()] + R.choice(m.group(1).split('|')) + s[m.end():]

W = lambda s: s.split()
EN = W("""report budget invoice contract resume cv essay thesis homework presentation slides notes recipe letter logo poster photo picture
video song playlist backup draft plan schedule calendar list manual guide book chapter story poem script code project website portfolio certificate diploma
passport license receipt bill tax taxes insurance bank statement salary payslip travel trip holiday vacation wedding birthday party family school work office
client customer meeting minutes agenda proposal quote order shipping label map ticket boarding pass hotel booking garden house kitchen car bike dog cat baby
music film movie game save font icon wallpaper screenshot scan drawing sketch design mockup research paper article summary exam test quiz biology history math
physics chemistry geography english french spanish art sport football health medical prescription doctor hospital gym training workout diet shopping groceries
furniture repair warranty archive old new final copy january february march april may june july august september october november december summer winter
spring autumn green blue red orange dark big small alpha beta release version data table numbers results survey form application interview job team marketing""")
FR = W("""rapport budget facture contrat cv dissertation mémoire devoir présentation diapos notes recette lettre logo affiche photo image vidéo chanson
sauvegarde brouillon planning liste manuel guide livre chapitre histoire poème projet site certificat diplôme passeport permis reçu impôts assurance banque
relevé salaire fiche voyage vacances mariage anniversaire fête famille école travail bureau client réunion devis commande plan billet hôtel réservation jardin
maison cuisine voiture vélo chien chat bébé musique film jeu police icône scan dessin croquis recherche article résumé examen biologie géographie maths anglais
espagnol sport foot santé ordonnance médecin hôpital entraînement courses meubles garantie archive ancien nouveau final copie janvier février mars avril juin
juillet août septembre octobre novembre décembre été hiver printemps automne vert bleu rouge grand petit version données tableau résultats formulaire candidature
entretien équipe stage attestation loyer électricité téléphone cours exercice corrigé lettre motivation quittance bulletin""")
EXT = W("pdf docx doc txt xlsx csv pptx png jpg jpeg mp3 mp4 mov wav zip rar 7z exe msi psd svg html py json epub odt gif heic iso ttf log md ai")
ZEXT = W("zip rar 7z zip zip tar.gz")
PEOPLE = W("""Sam Anna Paul Julie Marc Sofia Leo Emma Lucas Nina Omar Fatima Ali Yasmine Karim Chloé Hugo Léa Tom Kate John Mary David Sarah Mike Laura Peter
Inès Mehdi Clara Louis Jules Alice Ben Zoé Maria Carlos Ahmed Youssef Amina Pierre Claire Nathan Eva Max Rose Noah Mia""")
APPS = ["spotify","chrome","discord","steam","word","excel","powerpoint","outlook","firefox","edge","notepad","paint","photoshop","blender","figma","slack","teams","zoom",
"whatsapp","telegram","vs code","visual studio","obs","vlc","itunes","minecraft","fortnite","valorant","roblox","epic games","gimp","notion","calculator","la calculatrice",
"the calculator","settings","les paramètres","file explorer","the browser","le navigateur","mail","camera","premiere pro","after effects","unity","signal","skype","netflix",
"twitch","brave","opera","onenote","word pad","bloc-notes","le terminal","the terminal","task manager","battle.net","gog galaxy","lightroom","audacity","reaper","cursor","youtube","gmail","google","google maps","instagram","tiktok","snapchat","facebook","github","chatgpt","claude","messenger","amazon","disney plus","prime video","linkedin","reddit","pinterest","canva"]
CONS, VOW = "bcdfghjklmnprstvz", "aeiou"
def pseudo():
    return ''.join(R.choice(CONS)+R.choice(VOW)+(R.choice("nrslmtx") if R.random()<.3 else '') for _ in range(R.randint(1,3)))
def cap(s): return s[:1].upper()+s[1:]
def noun(fr): return R.choice(FR if fr else EN) if R.random()<.85 else pseudo()
def stem(fr):
    r=R.random(); a,b=noun(fr),noun(fr)
    if r<.30: s=a
    elif r<.50: s=a+R.choice(['_','-','_'])+b
    elif r<.58: s=a+R.choice(['','_','-'])+str(R.choice([1,2,3,4,10,12,2023,2024,2025,2026,2027,R.randint(1,9999)]))
    elif r<.66: s=cap(a)+cap(b)
    elif r<.72: s=R.choice(['IMG_','DSC','VID_','scan','doc','file','Screenshot_','WhatsApp_'])+str(R.randint(1,99999))
    elif r<.80: s=a+'_'+R.choice(['final','v2','v3','old','new','draft','copy','backup','1'])
    elif r<.88: s=pseudo()
    else: s=a+' '+b
    return cap(s) if R.random()<.25 else s
def fname(fr, ext=None): return stem(fr)+'.'+(ext or R.choice(EXT))
def phrase(fr):
    """a name said in words"""
    r=R.random(); n=lambda: noun(fr)
    if r<.42: s=n()
    elif r<.72: s=n()+' '+n()
    elif r<.80: s=n()+' '+str(R.choice([1,2,3,2024,2025,2026,R.randint(1,60)]))
    elif r<.88: s=(n()+R.choice([' de ',' de ',' et ',' à ',' pour '])+n()) if fr else (n()+R.choice([' for ',' to ',' and ',' with ',' of ',' from '])+n())
    elif r<.93: s=(n()+' de '+R.choice(PEOPLE)) if fr else (R.choice(PEOPLE)+"'s "+n())
    else: s=n()+' '+n()+' '+n()
    return cap(s) if R.random()<.3 else s
KEN=["pdfs","pictures","photos","images","videos","songs","mp3s","music files","documents","word files","excel files","zip files","pdf files","screenshots","text files","files","jpgs","pngs","movies","archives","installers","spreadsheets"]
KFR=["pdf","photos","images","vidéos","chansons","mp3","documents","fichiers word","fichiers excel","fichiers zip","fichiers pdf","captures d'écran","fichiers texte","fichiers","jpg","png","films","archives"]
def I(s): return '<I:'+s+'>'
def told(fr):
    """a file by when it came, or how big it is"""
    if fr:
        k=R.choice(["fichier","pdf","téléchargement","document","film","dossier","zip"]); f=R.choice(["photo","capture d'écran","image","vidéo","capture","chanson"]); d=R.choice(["d'hier","d'aujourd'hui","de ce matin","de cette semaine","de lundi"])
        return R.choice([f"le dernier {k}",f"mon dernier {k}",f"la dernière {f}",f"ma dernière {f}",f"le {k} {d}",f"la {f} {d}",f"le {k} que j'ai téléchargé",f"le dernier {k} que j'ai téléchargé",f"la {f} que j'ai prise {R.choice(['hier','ce matin'])}",f"le {k} le plus {R.choice(['récent','gros','lourd'])}",f"les plus gros fichiers",f"les gros fichiers"])
    k=R.choice(["file","pdf","download","document","photo","picture","screenshot","video","song","zip","image","movie"]); d=R.choice(["yesterday","today","this morning","this week","monday","last night"])
    return R.choice([f"the last {k}",f"my last {k}",f"the latest {k}",f"my latest {k}",f"the newest {k}",f"the most recent {k}",f"the {k} from {d}",f"yesterday's {k}",f"the {k} i {R.choice(['downloaded','saved','made','got'])}",f"the last {k} i {R.choice(['downloaded','took','saved'])}",f"the {k} i downloaded {d}",f"the biggest {R.choice(['file','files'])}",f"the {R.choice(['big','large','largest'])} files",f"my biggest files"])
def item(fr, folders=True, last=True, allk=True):
    if folders and R.random()<.10: return I(told(fr))
    r=R.random()
    if last and r<.09:
        return I(R.choice(["ça","cela","ce fichier","ce dossier","celui-ci","tout ça","le dernier"]) if fr else R.choice(["it","this","that","them","this file","that folder","these","this one","that file","those files","the last one"]))
    if allk and r<.20:
        k=R.choice(KFR if fr else KEN)
        return I(R.choice(["tous les ","toutes les ","tous mes ","toutes mes ","les ","mes "])+k if fr else R.choice(["all the ","all my ","every ","all ","the ","my ","all of my ","all of the "])+k)
    if allk and r<.23: return I(R.choice(["tout","tous les fichiers","tout le contenu"]) if fr else R.choice(["everything","all files","all the files","the whole lot"]))
    if r<.50:
        f=fname(fr)
        d=R.choice(["","","","le fichier ","mon ","le ","l'image "]) if fr else R.choice(["","","","the file ","my ","the ","file "])
        return I(d+f)
    if folders and r<.66:
        return I((R.choice(["le dossier ","mon dossier ","dossier ","le répertoire "])+phrase(fr)) if fr else R.choice(["the folder ","my folder ","folder ","the directory "])+phrase(fr) if R.random()<.7 or fr else R.choice(["the ","my "])+phrase(fr)+" folder")
    if r<.72: q=R.choice(['"%s"',"'%s'",'«%s»' if fr else '"%s"','“%s”']); return I(q%phrase(fr))
    d=R.choice(["le ","la ","mon ","ma ","mes ","les ","l'","","","le fichier ","le document ","la photo ","mon ancien ","mon vieux "]) if fr else R.choice(["the ","my ","","","the file ","my old ","the document ","the picture ","the photo ","that ","our ","the new "])
    return I(d+phrase(fr))
PEN=["desktop","downloads","documents","pictures","videos","music"]; PFR=["bureau","téléchargements","documents","images","vidéos","musique","photos"]
def place(fr, tag, noprep=False):
    r=R.random()
    if r<.55:
        p=R.choice(PFR if fr else PEN)
        if R.random()<.12: p=R.choice(PEN if fr else PEN+["downloads folder","documents folder","pictures folder"])
        d=(R.choice(["le ","mon ",""]) if p=="bureau" else R.choice(["","","mes ","les ","le dossier "])) if fr else R.choice(["","","my ","the "])
        s=d+p
    elif r<.80:
        s=(R.choice(["le dossier ","mon dossier ","dossier ","un dossier ","le dossier de "])+phrase(fr)) if fr else (R.choice(["the folder ","my folder ","folder ","a folder called "])+phrase(fr) if R.random()<.5 else R.choice(["the ","my "])+phrase(fr)+" folder")
    elif r<.90: s=R.choice(["","","my ","the "] if not fr else ["","","mon ","le "])+phrase(fr)
    elif r<.95: s=R.choice(PFR if fr else PEN)+'/'+noun(fr)
    else:
        s=("le dossier %s dans %s"%(phrase(fr),R.choice(PFR))) if fr else ("the folder %s in %s"%(phrase(fr),R.choice(["","my "])+R.choice(PEN)))
    return '<%s:%s>'%(tag,s)
def name(fr):
    r=R.random()
    s=phrase(fr) if r<.62 else stem(fr) if r<.80 else fname(fr) if r<.92 else phrase(fr)+' '+str(R.choice([1,2,2025,2026,2027]))
    if R.random()<.10: s='"%s"'%s
    elif R.random()<.35: s=cap(s)
    return '<N:%s>'%s

DEN=W("monday tuesday wednesday thursday friday saturday sunday"); DFR=W("lundi mardi mercredi jeudi vendredi samedi dimanche")
MEN=W("january february march april may june july august september october november december jan feb mar apr jun jul aug sept oct nov dec")
MFR=W("janvier février mars avril mai juin juillet août septembre octobre novembre décembre")
NEN=W("two three four five six seven eight nine ten fifteen twenty thirty forty"); NFR=W("deux trois quatre cinq six sept huit neuf dix quinze vingt trente quarante")
def dur(fr):
    r=R.random(); n=R.choice([1,2,3,4,5,8,10,12,15,20,25,30,40,45,50,60,90]) if R.random()<.8 else None
    if fr:
        if r<.12: return R.choice(["une demi-heure","une demi heure","un quart d'heure","une heure et demie","1h30","1 h 30","2h15","deux heures","une minute","une heure"])
        return "%s%s%s"%(n or R.choice(NFR),R.choice([" "," ",""]) if n else " ",R.choice(["minutes","minutes","min","secondes","heures","heure","minute","h","s","sec","mn"]))
    if r<.12: return R.choice(["half an hour","an hour","a minute","an hour and a half","1h30","1 hour 30 minutes","a couple of minutes","one hour","two hours and ten minutes"])
    return "%s%s%s"%(n or R.choice(NEN),R.choice([" "," ",""]) if n else " ",R.choice(["minutes","minutes","min","mins","seconds","hours","hour","minute","h","s","sec"]))
def clock(fr):
    h,m=R.randint(1,23),R.choice([0,0,0,15,30,45,R.randint(0,59)])
    if fr: return R.choice(["à %dh"%h,"à %dh%02d"%(h,m),"à %d heures"%h,"à %d:%02d"%(h,m),"vers %dh"%h,"%dh"%h,"%dh%02d"%(h,m),"à midi","à minuit","à %d h"%h,"à %s heures"%R.choice(NFR[:9]),"à %d heures et demie"%h])
    h12=h%12 or 12
    return R.choice(["at %d"%h12,"at %d%s"%(h12,R.choice(["am","pm"," am"," pm"])),"at %d:%02d"%(h12,m),"at %d:%02d%s"%(h12,m,R.choice(["am","pm"," PM"," AM"])),"%d%s"%(h12,R.choice(["am","pm"])),"at %02d:%02d"%(h,m),"%02d:%02d"%(h,m),"at noon","at midnight","around %d"%h12,"at %s"%R.choice(NEN[:10]),"at %s o'clock"%R.choice(NEN[:10]),"at half past %s"%R.choice(NEN[:10]),"by %d%s"%(h12,R.choice(["pm","am"]))])
def day(fr):
    r=R.random(); d=R.randint(1,31)
    if fr:
        if r<.35: return R.choice(["demain","demain","après-demain","aujourd'hui","ce soir","demain matin","demain soir","cet après-midi","demain après-midi","ce matin","cette nuit"])
        if r<.70: x=R.choice(DFR); return R.choice([x,x,x+" prochain",x+" matin",x+" soir","ce "+x,x+" %d"%d,"le "+x])
        if r<.88: return R.choice(["le %d"%d,"le %d %s"%(d,R.choice(MFR)),"le %d/%d"%(d,R.randint(1,12)),"%d %s"%(d,R.choice(MFR)),"le %d/%02d/%d"%(d,R.randint(1,12),R.choice([2026,2027]))])
        return R.choice(["la semaine prochaine","ce week-end","le mois prochain","dans deux jours","dans 3 jours","dans une semaine"])
    if r<.35: return R.choice(["tomorrow","tomorrow","tonight","today","this evening","tomorrow morning","tomorrow night","this afternoon","tomorrow evening","the day after tomorrow","later today"])
    if r<.70: x=R.choice(DEN); x=cap(x) if R.random()<.5 else x; return R.choice(["on "+x,x,"next "+x,"this "+x,x+" morning",x+" evening",x+" night","on "+x+" afternoon"])
    if r<.88: m=R.choice(MEN); m=cap(m) if R.random()<.6 else m; return R.choice(["on %s %d"%(m,d),"%s %d"%(m,d),"on the %dth"%d,"the %dth of %s"%(d,m),"%d %s"%(d,m),"on %d/%d"%(d,R.randint(1,12)),"on the 1st","on the 3rd","%s %dth"%(m,d)])
    return R.choice(["next week","this weekend","next month","in two days","in 3 days","in a week"])
def when(fr):
    r=R.random()
    if r<.38: return '<W:%s %s>'%(day(fr),clock(fr))
    if r<.58: return '<W:%s>'%day(fr)
    if r<.72: return '<W:%s>'%clock(fr)
    if r<.78: return '<W:%s %s>'%(clock(fr),day(fr))
    return '<W:%s%s>'%("dans " if fr else "in ",dur(fr))

OBJ=W("milk bread eggs flowers tickets medicine batteries coffee fruit paper stamps chocolate shoes paint soap rice cheese water gift cake")
OFR=["du lait","du pain","des œufs","des fleurs","les billets","les médicaments","des piles","du café","des fruits","du papier","des timbres","du chocolat","un cadeau","un gâteau","du riz","du fromage","de l'eau"]
WHO_EN=["mom","my mom","dad","the dentist","the doctor","the bank","my boss","grandma","the landlord","the plumber","my sister","my brother","the vet","the school","the garage"]
WHO_FR=["maman","ma mère","papa","le dentiste","le médecin","la banque","mon patron","mamie","le propriétaire","le plombier","ma sœur","mon frère","le véto","l'école","le garage"]
def who(fr): return R.choice(PEOPLE) if R.random()<.45 else R.choice(WHO_FR if fr else WHO_EN)
def task(fr):
    n,w=noun(fr),who(fr)
    if fr: return R.choice([f"appeler {w}",f"appeler {w}",f"rappeler {w}",f"acheter {R.choice(OFR)}",f"acheter {R.choice(OFR)} et {R.choice(OFR)}",f"envoyer le {n} à {w}",f"payer {R.choice(['le loyer','la facture','les impôts','l’électricité','la cantine'])}",
        f"sortir {R.choice(['les poubelles','le chien','le linge','la viande'])}",f"écrire à {w}",f"finir le {n}",f"rendre le {n}",f"préparer {R.choice(['le dîner','la réunion','mes affaires','le sac'])}",f"arroser les plantes",f"prendre mes médicaments",f"réviser {n}",f"réserver {R.choice(['le restaurant','un hôtel','le train'])}",
        f"aller chercher {w}",f"aller {R.choice(['à la salle','à la poste','au marché','chez le coiffeur'])}",f"imprimer le {n}",f"nettoyer la {R.choice(['cuisine','chambre','voiture'])}",f"éteindre le four",f"faire {R.choice(['les courses','la vaisselle','mes devoirs','une pause','le ménage'])}",f"boire de l'eau",f"vérifier {n}",f"regarder {n}",f"parler à {w} du {n}"])
    return R.choice([f"call {w}",f"call {w}",f"call {w} back",f"text {w}",f"email {w}",f"buy {R.choice(OBJ)}",f"buy {R.choice(OBJ)} and {R.choice(OBJ)}",f"get {R.choice(OBJ)}",f"send the {n} to {w}",f"send {w} the {n}",f"pay the {R.choice(['rent','bills','electricity bill','taxes','invoice'])}",
        f"take out the {R.choice(['trash','bins','dog','meat','laundry'])}",f"walk the dog",f"finish the {n}",f"finish my {n}",f"submit the {n}",f"water the {R.choice(['plants','garden','flowers'])}",f"take my {R.choice(['medicine','pills','vitamins'])}",f"study {n}",f"book {R.choice(['a table','the hotel','a flight','the train'])}",
        f"pick up {w}",f"go to the {R.choice(['gym','bank','store','post office','doctor'])}",f"print the {n}",f"clean the {R.choice(['kitchen','car','room'])}",f"turn off the oven",f"do the {R.choice(['dishes','shopping','laundry','homework'])}",f"drink water",f"take a break",f"check the {n}",f"check on {w}",f"back up my {n}",f"talk to {w} about the {n}",f"watch the {n}",f"feed the cat"])
def thing(fr):
    n,w=noun(fr),who(fr)
    if fr: return R.choice([f"le rendez-vous avec {w}",f"la réunion avec {w}",f"la réunion",f"l'anniversaire de {w}",f"le cours de {n}",f"le {n}",f"l'examen de {n}",f"le match",f"le rendez-vous chez {w}"])
    return R.choice([f"the meeting with {w}",f"the meeting",f"{w}'s birthday",f"my {n} class",f"the {n}",f"the {n} exam",f"the match",f"my appointment with {w}",f"the call with {w}",f"dinner with {w}"])
def fact(fr):
    n,w,m=noun(fr),who(fr),noun(fr)
    if fr: return R.choice([f"le code de {R.choice(['la porte','l’alarme','l’immeuble'])} est {R.randint(100,9999)}",f"{w} aime {R.choice(OFR)}",f"{w} préfère {R.choice(['le thé','le café','le bleu'])}",f"{w} est allergique {R.choice(['aux noix','au lait','aux chats'])}",f"la voiture est garée {R.choice(['au niveau 2','rue Pasteur','derrière la gare'])}",
        f"les clés sont {R.choice(['chez maman','dans le tiroir','sous le pot'])}",f"le {n} est dans le {m}",f"j'ai prêté le {n} à {w}",f"ma taille est {R.choice(['du 42','M','L'])}",f"{w} habite au {R.randint(1,99)}",f"le train part du quai {R.randint(1,20)}",f"{w} s'appelle {R.choice(PEOPLE)}",f"mon {n} est {m}",f"{R.choice(OFR)}, {R.choice(OFR)}, {R.choice(OFR)}",f"le numéro de {n} est le {R.randint(1,999)}"])
    return R.choice([f"the {R.choice(['door','alarm','gate','garage','locker'])} code is {R.randint(100,9999)}",f"{w} likes {R.choice(OBJ)}",f"{w} prefers {R.choice(['tea','coffee','blue','the window seat'])}",f"{w} is allergic to {R.choice(['nuts','milk','cats'])}",f"the car is parked {R.choice(['on level 2','behind the station','on Main Street'])}",
        f"the keys are {R.choice(['at moms','in the drawer','under the pot'])}",f"the {n} is in the {m}",f"i lent the {n} to {w}",f"my size is {R.choice(['42','M','L','10'])}",f"{w} lives at number {R.randint(1,99)}",f"the train leaves from platform {R.randint(1,20)}",f"{w}'s dog is called {R.choice(PEOPLE)}",f"my {n} is {m}",f"{R.choice(OBJ)}, {R.choice(OBJ)}, {R.choice(OBJ)}",f"{R.choice(OBJ)} and {R.choice(OBJ)}",f"the {n} number is {R.randint(1,9999)}",f"i need a new {n}"])

# ---- files: verbs, English (as said) and French (order, infinitive)
def files(act, fr):
    i=lambda **k: item(fr,**k); F=lambda: place(fr,'F'); T=lambda: place(fr,'T'); N=lambda: name(fr)
    two=lambda: i(last=False)+(" et " if fr else " and ")+i(last=False,allk=False) if R.random()<.10 else i()
    if not fr:
        frm=lambda p=.25: " "+R.choice(["from","from","in","that is in","out of","on"])+" "+F() if R.random()<p else ""
        to=lambda: R.choice(["to","to","into","in","onto","on","over to","inside"])+" "+T()
        if act=='move':
            v=R.choice(W("move move move put put transfer bring drag drop take send shift place stick relocate throw"))
            return R.choice([f"{v} {two()}{frm()} {to()}"]*8+[f"move {two()} {R.choice(['from','out of'])} {F()} {to()}",f"take {two()} {R.choice(['from','out of','off'])} {F()} and {R.choice(['put','drop','move'])} {R.choice(['it','them'])} {to()}",
              f"i (want|need|would like) {two()} (moved |){to()}",f"i (want|need) {i()} out of {F()} and into {T()}",f"{two()} should (go|be) {to()}",f"{two()} goes {to()}",f"{v} {R.choice(['from'])} {F()} {to()} {two()}",f"get {two()} {to()}",f"{v} {i()} {R.choice(['there','over there'])}, {to()}"])
        if act=='copy':
            return R.choice([f"copy {two()}{frm()} {to()}"]*5+[f"copy {two()}",f"duplicate {two()}",f"duplicate {two()} {to()}",f"(make|create|do) a (copy|duplicate) of {two()}",f"(make|put|save|leave|create) a copy of {two()}{frm(.1)} {to()}",f"i (want|need) a copy of {two()} {to()}",f"clone {i()} {to()}",f"back up {two()} {to()}",f"copy {two()} over {to()}"])
        if act=='zip':
            v=R.choice(["zip","zip","zip up","compress","archive","pack","zip together"])
            nm=lambda: R.choice(["","","",f" (and call it|called|named|as|and name it|into) {N()}"])
            return R.choice([f"{v} {two()}{frm(.2)}{nm()}"]*7+[f"(make|create|do) a (zip|zip file|archive) (of|with|from) {two()}{frm(.2)}{nm()}",f"(make|create) (a zip|an archive) (called|named) {N()} (with|from) {two()}",f"turn {two()} into a zip{nm()}",f"put {two()} in a zip{nm()}",f"i (want|need) {two()} (zipped|as a zip|compressed)",f"zip {two()} {to()}"])
        if act=='unzip':
            z=lambda: I(R.choice(["","","the ","my "])+fname(fr,R.choice(ZEXT))) if R.random()<.5 else I(R.choice(["the archive","the zip","that zip","the zip file","this archive","it","the "+phrase(fr)+" zip","the archive "+phrase(fr),"the zip "+phrase(fr),"my "+phrase(fr)])) if R.random()<.8 else i(folders=False)
            v=R.choice(["unzip","unzip","extract","unpack","decompress","uncompress","unarchive","open up"][:7])
            return R.choice([f"{v} {z()}{frm(.15)}"]*5+[f"{v} {z()} {to()}",f"{v} {z()} here",f"extract the (files|contents) (from|of) {z()}",f"extract the (files|contents) (from|of) {z()} {to()}"])
        if act=='rename':
            return R.choice([f"rename {i()}{frm(.15)} (to|to|as|into) {N()}"]*5+[f"rename {i()} {N()}",f"call {i()} {N()}",f"call {i()} {N()} instead",f"(change|set) the name of {i()} to {N()}",f"change {i()}'s name to {N()}".replace(">'s",">"),f"name {i()} {N()}",f"give {i()} the name {N()}",f"{i()} should be (called|named) {N()}",f"i want {i()} to be (called|named) {N()}"])
        if act=='new_folder':
            f=R.choice(["folder","new folder","folder","directory","new directory"]); v=R.choice(["create","make","add","create","make","set up","open up","start"][:6])
            at=lambda p=.5: " "+R.choice(["in","on","inside","under"])+" "+T() if R.random()<p else ""
            return R.choice([f"{v} a {f} (called|named|for|) {N()}{at()}"]*5+[f"{v} me a {f} (called|named) {N()}{at()}",f"{v} a {f}{at(1)} (called|named) {N()}",f"{v} a {f}{at(1)} and call it {N()}",f"new folder {N()}{at(.3)}",f"new folder (called|named) {N()}{at(.3)}",f"i (need|want|would like) a {f} (called|named|for|) {N()}{at(.3)}",f"{v} {f} {N()}{at(.3)}",f"make a {N()} folder{at()}",f"{v} a {f}{at(.4)}"])
        if act=='delete':
            v=R.choice(["delete","delete","delete","remove","trash","bin","erase","throw away","get rid of","throw out","dump","discard","wipe"])
            return R.choice([f"{v} {two()}{frm(.3)}"]*7+[f"(put|move|throw|send|drop|chuck) {two()} (in|into|to) the (trash|bin|recycle bin|garbage)",f"i (don't need|no longer need) {two()} (anymore|any more|), (delete|remove|trash) it",f"throw {two()} away",f"i want {i()} (gone|deleted)",f"{two()} can go (in the trash|in the bin)"])
        if act=='find':
            j=lambda: i(last=False,allk=False)
            return R.choice([f"(find|find|search for|look for|locate|search) {j()}{frm(.15)}"]*4+[f"(find|get) me {j()}",f"where (is|are|did i put|did i save|did i leave|could be|can i find|is the file) {j()}",f"where's {j()}",f"i (can't|cannot|can not) find {j()} (anymore|)",f"i('ve|) lost {j()}",f"i('m| am) looking for {j()}",f"do i (have|still have) (a file called|a file named|the file) {j()}",f"(help me find|have you seen|do you know where) {j()} (is|)",f"(search|look) for a (file|folder|document) (called|named) {j()}",f"(which|what) folder is {j()} in"])
        a=lambda: I(R.choice(APPS)) if R.random()<.55 else i(allk=False)
        return R.choice([f"(open|open|open|launch|start|run|open up|fire up|start up|bring up|load) {a()}"]*6+[f"open {i()}{frm(1)}",f"show me {i(allk=False)}",f"i (want|need|would like) to (open|see|use) {a()}",f"get {I(R.choice(APPS))} (going|running|open)",f"let me see {i(allk=False)}",f"open {a()} for me",f"pull up {a()}",f"let's play {I(R.choice(APPS[25:30]))}"])
    # French
    inf=R.random()<.3
    def v(imp,infi): return R.choice(["tu peux ","peux-tu ","tu pourrais ","il faut ","je veux ","j'aimerais ","je voudrais ","pourrais-tu ","est-ce que tu peux ","tu veux bien "])+infi if inf else imp
    frm=lambda p=.25: " "+R.choice(["de","depuis","dans","qui est dans","du dossier","de","sur"])+" "+F() if R.random()<p else ""
    to=lambda: R.choice(["dans","dans","vers","sur","à","dans"])+" "+T()
    le=lambda: '-'+I(R.choice(["le","la","les"]))
    clit=lambda: R.choice(["tu peux ","peux-tu ","tu pourrais "])+I(R.choice(["le","la","les"]))+" "
    if act=='move':
        a,b=R.choice([("déplace","déplacer")]*3+[("mets","mettre")]*3+[("transfère","transférer"),("range","ranger"),("bouge","bouger"),("envoie","envoyer"),("glisse","glisser"),("place","placer"),("amène","amener")])
        return R.choice([f"{v(a,b)} {two()}{frm()} {to()}"]*8+[f"{a}{le()} {to()}",f"{clit()}{b} {to()}",f"{a}-moi {two()} {to()}",f"prends {two()} (de|dans|sur) {F()} et mets-(le|la|les) {to()}",f"{two()} doit aller {to()}",f"{two()} va {to()}"])
    if act=='copy':
        return R.choice([f"{v('copie','copier')} {two()}{frm()} {to()}"]*5+[f"{v('copie','copier')} {two()}",f"{v('duplique','dupliquer')} {two()}",f"{v('fais','faire')} une copie de {two()}",f"{v('fais','faire')} une copie de {two()} {to()}",f"{v('mets','mettre')} une copie de {two()} {to()}",f"copie{le()} {to()}",f"{clit()}copier {to()}",f"je veux une copie de {two()} {to()}",f"{v('sauvegarde','sauvegarder')} {two()} {to()}"])
    if act=='zip':
        nm=lambda: R.choice(["","","",f" (et appelle-le|nommé|appelé|sous le nom) {N()}"])
        a,b=R.choice([("zippe","zipper"),("compresse","compresser"),("archive","archiver"),("zip","zipper")])
        return R.choice([f"{v(a,b)} {two()}{frm(.2)}{nm()}"]*6+[f"{v('fais','faire')} un (zip|fichier zip) (de|avec) {two()}{nm()}",f"{v('fais','faire')} une archive (de|avec) {two()}{nm()}",f"{v('crée','créer')} (un zip|une archive) (de|avec) {two()}{nm()}",f"{a}{le()}",f"{clit()}{b}",f"{a}-moi {two()}",f"tu peux me {b} {two()}",f"{v('mets','mettre')} {two()} dans un zip{nm()}",f"{v('crée','créer')} un zip (nommé|appelé) {N()} avec {two()}"])
    if act=='unzip':
        z=lambda: I(R.choice(["","","le ","l'archive "])+fname(fr,R.choice(ZEXT))) if R.random()<.55 else I(R.choice(["l'archive","le zip","ce zip","cette archive","le fichier zip","ça","le zip "+phrase(fr),"l'archive "+phrase(fr),"mon "+phrase(fr)]))
        a,b=R.choice([("dézippe","dézipper"),("décompresse","décompresser"),("extrais","extraire"),("dézippe","dézipper"),("extraie","extraire"),("ouvre l'archive","ouvrir l'archive")][:5])
        return R.choice([f"{v(a,b)} {z()}{frm(.15)}"]*5+[f"{v(a,b)} {z()} {to()}",f"{a}{le()}",f"{clit()}{b}",f"{v(a,b)} {z()} ici",f"{v('extrais','extraire')} (les fichiers|le contenu) de {z()}"])
    if act=='rename':
        return R.choice([f"{v('renomme','renommer')} {i()}{frm(.15)} (en|en|en|par|comme) {N()}"]*5+[f"{v('renomme','renommer')} {i()} {N()}",f"{v('appelle','appeler')} {i()} {N()}",f"{v('change','changer')} le nom de {i()} (en|par|pour) {N()}",f"renomme{le()} (en|) {N()}",f"{clit()}renommer (en|) {N()}",f"appelle{le()} {N()}",f"{v('donne','donner')} le nom {N()} à {i()}",f"{i()} doit s'appeler {N()}"])
    if act=='new_folder':
        a,b=R.choice([("crée","créer")]*3+[("fais","faire"),("ajoute","ajouter"),("crée-moi","me créer"),("fais-moi","me faire")])
        at=lambda p=.5: " "+R.choice(["dans","sur","dans"])+" "+T() if R.random()<p else ""
        return R.choice([f"{v(a,b)} un (dossier|nouveau dossier|dossier|répertoire) (nommé|appelé|pour||||qui s'appelle) {N()}{at()}"]*6+[f"{v(a,b)} un (dossier|nouveau dossier){at(1)} (nommé|appelé|qui s'appelle) {N()}",f"nouveau dossier {N()}{at(.3)}",f"(il me faut|j'ai besoin d'|je veux) un dossier {N()}{at(.3)}".replace("d' un","d'un"),f"{v(a,b)} un nouveau dossier{at(.4)}"])
    if act=='delete':
        a,b=R.choice([("supprime","supprimer")]*4+[("efface","effacer"),("jette","jeter"),("enlève","enlever"),("vire","virer"),("détruis","détruire"),("débarrasse-moi de","te débarrasser de")])
        return R.choice([f"{v(a,b)} {two()}{frm(.3)}"]*6+[f"{v(R.choice(['mets','jette','envoie']),'mettre')} {two()} (à la|dans la) (corbeille|poubelle)",f"{a.split('-')[0]}{le()}" if ' ' not in a else f"supprime{le()}",f"{clit()}supprimer",f"je n'ai plus besoin de {two()}, (supprime|jette|efface)-le",f"{two()} à la poubelle"])
    if act=='find':
        j=lambda: i(last=False,allk=False)
        return R.choice([f"{v(R.choice(['trouve','cherche','recherche','retrouve']),'trouver')} {j()}{frm(.15)}"]*4+[f"(trouve|cherche|retrouve)-moi {j()}",f"où (est|sont|se trouve|j'ai mis|j'ai rangé|est passé|est le fichier|ai-je mis) {j()}",f"je (ne|) (trouve|retrouve) (pas|plus) {j()}",f"j'ai perdu {j()}",f"c'est où {j()}",f"{j()} (il|elle) est où",f"tu sais où est {j()}",f"(cherche|trouve) un (fichier|dossier|document) (nommé|appelé|qui s'appelle) {j()}",f"est-ce que j'ai (un fichier|le fichier) {j()}",f"dans quel dossier est {j()}"])
    a=lambda: I(R.choice(APPS)) if R.random()<.55 else i(allk=False)
    p,q=R.choice([("ouvre","ouvrir")]*4+[("lance","lancer")]*2+[("démarre","démarrer"),("affiche","afficher")])
    return R.choice([f"{v(p,q)} {a()}"]*6+[f"{p}-moi {a()}",f"tu peux m'ouvrir {a()}",f"tu peux me lancer {I(R.choice(APPS))}",f"ouvre {i()}{frm(1)}",f"montre-moi {i(allk=False)}",f"je veux (voir|ouvrir) {a()}",f"ouvre{le()}",f"{clit()}ouvrir",f"fais-moi voir {i(allk=False)}"])

NUM=lambda: str(R.choice([R.randint(0,100),10,20,30,40,50,60,70,80,100]))
RAD_EN=["wifi","wi-fi","the wifi","the wi-fi","my wifi","bluetooth","the bluetooth","bluetooth","airplane mode","flight mode","the hotspot","mobile hotspot"]
RAD_FR=["le wifi","le wi-fi","wifi","mon wifi","le bluetooth","bluetooth","le mode avion","le partage de connexion","le point d'accès"]
DEV_EN=["my earbuds","my airpods","airpods","my headphones","the headphones","my headset","the speaker","my bluetooth speaker","my galaxy buds","my buds","the jbl speaker","my sony headphones","my earphones"]
DEV_FR=["mes écouteurs","mes airpods","les airpods","mon casque","le casque","l'enceinte","mon enceinte bluetooth","mes galaxy buds","mes buds","l'enceinte jbl","mon casque sony"]
GAMES=["minecraft","fortnite","valorant","roblox","elden ring","hades","stardew valley","rocket league","gta 5","gta v","cyberpunk 2077","the witcher 3","fifa 26","ea fc 26","league of legends","counter strike 2","cs2","hollow knight","celeste","terraria","among us","overwatch","apex legends","genshin impact","sea of thieves","forza horizon 5","the sims 4","portal 2","red dead redemption 2","baldur's gate 3","palworld","helldivers 2","assassin's creed","call of duty","god of war","resident evil 4"]
ARTISTS=["the demo band","daft punk","adele","stromae","queen","coldplay","rihanna","drake","the weeknd","beyoncé","angèle","aya nakamura","jul","gims","billie eilish","eminem","kendrick lamar","taylor swift","bad bunny","ed sheeran","michael jackson","the beatles","dj snake","soolking","cheb khaled","bruno mars","arctic monkeys","metallica","hans zimmer","mozart"]
def song(fr):
    """what one wants to hear or play"""
    r=R.random(); a=R.choice(ARTISTS)
    t=R.choice([noun(fr)+" "+noun(fr),pseudo()+" "+pseudo(),R.choice(["the ",""])+R.choice(["night","river","summer","city","fire","rain","moon","heart","road","blue","dream"])+" "+R.choice(["song","light","dance","story","again","drive","lover","eyes"]),pseudo()])
    if r<.3: return a
    if r<.62: return t+(" de " if fr else " by ")+a
    if r<.78: return t
    if r<.9: return R.choice(GAMES)
    return (R.choice(["ma playlist ","la playlist "])+R.choice(["chill","sport","du matin","rap",noun(fr)])) if fr else R.choice(["my chill playlist","my workout playlist","my "+noun(fr)+" playlist","the playlist "+noun(fr),"some jazz","some lofi"])
def query(fr):
    """what one looks for on the web"""
    n,w=noun(fr),R.choice(PEOPLE); t=R.choice(TOP_FR if fr else TOP_EN)
    if fr: return R.choice([t,t,n,n+" "+noun(fr),"recette de "+n,"un hôtel à "+R.choice(["paris","rome","alger","tunis"]),"comment "+R.choice(["faire un gâteau","plier une chemise","apprendre le piano","installer "+R.choice(APPS)]),"la météo à "+R.choice(["lyon","paris","casablanca"]),"le prix d'un "+n,"des vols pas chers","les horaires du "+n,"qui a gagné le match",n+" pas cher","le score du match","une vidéo de "+n,pseudo()+" "+n])
    return R.choice([t,t,n,n+" "+noun(fr),n+" recipe","hotels in "+R.choice(["paris","rome","london","tokyo"]),"how to "+R.choice(["bake a cake","fold a shirt","learn the piano","tie a tie","install "+R.choice(APPS)]),"the weather in "+R.choice(["paris","london","new york"]),"the price of a "+n,"cheap flights","the opening hours of the "+n,"who won the game","cheap "+n,"the score of the game","a video of "+n,pseudo()+" "+n,"best "+n+" 2026",w+" "+pseudo()])
def simple(fr):
    """the intents with few or no words to find"""
    n=NUM(); D='<W:%s>'%dur(fr); t=task(fr); th=thing(fr); x=lambda s:'<X:%s>'%s
    F=place(fr,'F') if R.random()<.35 else '<F:%s>'%R.choice(["bureau","mon bureau","téléchargements","mes téléchargements","mes documents","le dossier téléchargements","images"] if fr else ["desktop","my desktop","downloads","my downloads","the downloads folder","my documents","pictures","my pictures folder"])
    song_e="(song|track|one|music|tune|)"; pc_e="(computer|pc|laptop|machine|screen)"; pc_f="(l'ordinateur|l'ordi|le pc|mon pc|mon ordi|l'écran)"
    ap='<I:%s>'%R.choice(APPS+[noun(fr),pseudo()]); q='<I:%s>'%query(fr)
    pc=R.choice(["le pc","l'ordi","l'ordinateur","mon pc","mon ordi","mon ordinateur","windows","la machine","le portable"] if fr else ["the pc","my pc","the computer","my computer","the laptop","my laptop","windows","this computer","the machine"])
    A=lambda:'<I:%s>'%R.choice(APPS); rad='<I:%s>'%R.choice(RAD_FR if fr else RAD_EN); dev='<I:%s>'%(R.choice(DEV_FR if fr else DEV_EN) if R.random()<.85 else pseudo()+' '+R.choice(["buds","pro","speaker"])); sg='<I:%s>'%song(fr); gm='<I:%s>'%R.choice(GAMES)
    wn=A() if R.random()<.8 else '<I:%s>'%(R.choice(["cette fenêtre","ça","la fenêtre"]) if fr else R.choice(["this window","this","it","the window"])); wq=when(fr)
    if fr: return {
    'switch_on':[f"(active|allume|mets|rallume|remets|lance|réactive) {rad}",f"(tu peux|peux-tu) (activer|allumer|mettre|remettre) {rad}",f"{rad} (on|activé)",f"je veux {rad} (allumé|activé|en marche)"],
    'switch_off':[f"(désactive|éteins|coupe|enlève|arrête) {rad}",f"(tu peux|peux-tu) (désactiver|éteindre|couper|enlever) {rad}",f"{rad} off",f"plus besoin (de|du) {rad}"],
    'connect':[f"(connecte|branche|relie|reconnecte|associe) {dev}",f"(connecte|branche)-toi à {dev}",f"(tu peux|peux-tu) connecter {dev}",f"mets le son (sur|dans) {dev}",f"je veux écouter (avec|sur) {dev}"],
    'disconnect':[f"(déconnecte|débranche|dissocie) {dev}",f"(tu peux|peux-tu) déconnecter {dev}"],
    'left':[f"(mets|place|colle|range|déplace|cale) {wn} (à|sur la) gauche(| de l'écran)",f"{wn} à gauche"],
    'right':[f"(mets|place|colle|range|déplace|cale) {wn} (à|sur la) droite(| de l'écran)",f"{wn} à droite"],
    'tile':[f"(mets|place|affiche|range) {A()} et {A()} côte à côte",f"{A()} et {A()} côte à côte",f"(partage|divise|coupe) l'écran (entre|avec) {A()} et {A()}",f"(mets|place) {A()} à côté de {A()}",f"{A()} à gauche et {A()} à droite"],
    'big':[f"(agrandis|maximise) {wn}",f"(mets|passe) {wn} en (plein écran|grand)",f"{wn} en (plein écran|grand)"],
    'small':[f"(réduis|minimise|cache) {wn}",f"(mets|range) {wn} dans la barre des tâches",f"cache-moi {wn}"],
    'front':[f"(passe|va|bascule|retourne|reviens) (sur|à|vers) {A()}",f"(mets|ramène|affiche) {A()} (devant|au premier plan)",f"montre-moi {A()}, (il est caché|je ne le vois plus)"],
    'play_it':[f"(joue|mets|lance|passe)(-moi|) {sg}",f"(joue|mets|lance|passe)(-moi|) (la chanson|le morceau|le titre|la musique) {sg}",f"je veux (écouter|entendre) {sg}",f"(tu peux|peux-tu) (jouer|mettre|passer) {sg}",f"(on joue à|jouons à|lance le jeu|je veux jouer à) {gm}",f"mets du {'<I:%s>'%R.choice(ARTISTS)}"],
    'change_note':[f"(décale|déplace|repousse|reporte|avance|change|mets) (mon rappel|le rappel) (pour|de|d') {x(t)} (à|au|pour|) {wq}",f"(décale|déplace|repousse|reporte|avance|change) {x(th)} (à|au|pour|) {wq}",f"(rappelle-moi|préviens-moi) plutôt {wq} (de|d'|pour) {x(t)}",f"finalement {x(th)} c'est {wq}",f"{x(th)} est (décalé|reporté|repoussé) (à|au|pour|) {wq}, change mon rappel"],
    'close':[f"(ferme|quitte|coupe|tue|arrête|éteins) {ap}",f"(ferme|quitte|arrête)(-moi|) (l'appli|l'application|le programme|la fenêtre|le logiciel|la fenêtre de) {ap}",f"(tu peux|peux-tu|tu pourrais) (fermer|quitter|couper|arrêter) {ap}",f"j'ai (fini avec|plus besoin de) {ap}(|, ferme-le|, ferme)",f"je n'ai plus besoin de {ap}, (ferme|quitte)-(le|la)",f"(ferme|quitte|vire) {R.choice(['<I:cette fenêtre>','<I:ça>','<I:cette appli>','<I:la fenêtre>','<I:ce programme>','<I:cette application>'])}","(ferme|quitte)-<I:(le|la)>"],
    'web':[f"(cherche|recherche|trouve|regarde)(-moi|) {q} sur (internet|google|le web|le net|youtube)",f"(cherche|recherche|regarde|va voir) sur (internet|google|le web|le net|youtube) {q}",f"(google|googlise) {q}",f"(fais|lance) une recherche (google |internet |web |)(sur|:) {q}",f"(tu peux|peux-tu) (chercher|rechercher|regarder) {q} sur (internet|google|le web|youtube)",f"(renseigne-toi|cherche des infos) sur {q}"],
    'brighter':["(monte|augmente|hausse) (un peu |encore |)la luminosité(| de l'écran| un peu| stp)","(plus de|un peu plus de) (luminosité|lumière à l'écran)","(l'écran est|c'est) trop (sombre|foncé|noir)(| là)","(éclaire|éclaircis|illumine) (l'écran|mon écran)","(écran|un écran|mets l'écran) plus (lumineux|clair)","je (vois|distingue) rien (à|sur) l'écran, (éclaire|monte la luminosité)"],
    'dimmer':["(baisse|diminue|réduis) (un peu |encore |)la luminosité(| de l'écran| un peu| stp)","moins de (luminosité|lumière à l'écran)","(l'écran est|l'écran|la luminosité est) (trop|bien trop) (lumineux|clair|fort|forte)","(assombris|tamise) (l'écran|mon écran)","(écran|mets l'écran) (plus sombre|moins lumineux|moins clair)","l'écran me (fait mal aux yeux|brûle les yeux|pique les yeux)"],
    'brightness':[f"(mets|règle|passe|monte|baisse|fixe) la luminosité (à|sur) {n}(| %|%| pour cent)",f"luminosité (à|) {n}(| %|%)",f"(l'écran|la lumière de l'écran) à {n} (%|pour cent)"],
    'shutdown':[f"(éteins|arrête|coupe) (complètement |){pc}",f"(tu peux|peux-tu) (éteindre|arrêter) {pc}",f"(éteins|arrête) tout",f"extinction (du pc|de l'ordi|)","(mets|passe) (le pc|l'ordi) hors tension","je vais (dormir|me coucher), éteins (le pc|l'ordi|tout)"],
    'restart':[f"(redémarre|relance|reboote|rallume) {pc}",f"(tu peux|peux-tu) (redémarrer|relancer|rebooter) {pc}","(redémarre|reboot|redémarrage)","(fais|lance) un redémarrage(| du pc)",f"(éteins|arrête) et (rallume|redémarre) {pc}"],
    'sleep':[f"(mets|passe|met) {pc} en (veille|mode veille|veille prolongée)","(en veille|mise en veille|mode veille)","(mets|passe)-(le|toi) en veille",f"(endors|fais dormir) {pc}","(tu peux|peux-tu) mettre (le pc|l'ordi) en veille"],
    'empty_bin':["(vide|nettoie|purge) (la|ma) (corbeille|poubelle)(| du pc| windows)","(tu peux|peux-tu) (vider|nettoyer) (la|ma) (corbeille|poubelle)","(supprime|efface) (tout ce qu'il y a|le contenu|tout) (dans|de) la corbeille","la corbeille est pleine(, vide-la|)","corbeille à vider"],
    'dark':["(mets|passe|active|bascule|allume) (le pc |windows |l'ordi |tout |)(en |le |)(mode|thème) (sombre|nuit|noir|foncé)","(mode|thème) (sombre|noir|foncé)","(mets|passe) tout en (noir|sombre)","(enlève|désactive|quitte) le (mode|thème) (clair|blanc)"],
    'light':["(mets|passe|active|bascule) (le pc |windows |l'ordi |tout |)(en |le |)(mode|thème) (clair|jour|blanc)","(mode|thème) (clair|blanc)","(enlève|désactive|quitte|retire) le (mode|thème) (sombre|nuit|noir)"],
    'tidy':[f"(range|trie|organise|nettoie|classe|réorganise) {F}",f"(mets|remets) (de l'ordre|un peu d'ordre) dans {F}",f"fais (le ménage|du rangement|le tri|un peu de rangement) dans {F}",f"{F} est (en désordre|en bazar|un vrai bazar|le bordel), (range|trie|occupe-t'en)",f"tu peux (ranger|trier|organiser|nettoyer) {F}",f"(trie|range|classe) les fichiers (de|dans|sur) {F}"],
    'timer':[f"(mets|lance|démarre|fais|règle) (un|le) (minuteur|chrono|timer|compte à rebours|minuterie) (de|pour|) {D}",f"(minuteur|chrono|timer|minuterie) (de|) {D}",f"compte {D}",f"(réveille|préviens|bipe)-moi dans {D}",f"sonne dans {D}",f"dis-moi quand {D} (sont passées|sont passés|se sont écoulées)",f"{D} (de minuteur|de chrono|au chrono)",f"chronomètre {D}"],
    'no_timer':["(annule|arrête|stoppe|enlève|coupe|supprime|éteins) (le|mon|ce) (minuteur|chrono|timer|compte à rebours|minuterie)","plus (besoin de|de) (minuteur|chrono|timer)","laisse tomber le (minuteur|chrono)"],
    'volume':[f"(mets|règle|monte|baisse|passe|fixe) le (volume|son) (à|sur) {n}(| %|%| pour cent)",f"(volume|son) (à|) {n}(| %|%| pour cent)",f"je veux le (son|volume) à {n}",f"mets {n}(%| %| pour cent) de (volume|son)"],
    'louder':["(monte|augmente|hausse) (un peu |encore |)(le |)(son|volume)","(monte|augmente) (le |)(son|volume) (un peu|encore|stp|)","(plus|un peu plus|encore plus|beaucoup plus) fort","(je n'entends|j'entends) (rien|pas|pas bien|plus rien)","(c'est|c est|le son est|la musique est) (pas assez fort|trop bas|trop faible)","mets (plus|un peu plus) fort","mets le son plus fort","monte un peu","augmente un peu","du son","plus de (son|volume)"],
    'softer':["(baisse|diminue|réduis) (un peu |encore |)(le |)(son|volume)","(baisse|diminue) (le |)(son|volume) (un peu|encore|stp|)","(moins|un peu moins|beaucoup moins) fort","(c'est|c est|le son est|la musique est|ça joue) (beaucoup |bien |)(trop fort|trop élevé)","mets (moins|un peu moins) fort","baisse un peu ça","baisse d'un cran","moins de (son|volume|bruit)","plus (bas|doucement) (la musique|le son|)","tu me casses les oreilles"],
    'mute':["(coupe|éteins|enlève|supprime|désactive) (complètement |)(le|tout le) (son|volume)","(coupe|éteins) le son (de l'ordi|du pc|complètement|maintenant|)","mets (en |)(sourdine|muet|silencieux)","mets (l'ordi|le pc|le son) en (sourdine|silencieux|muet)","(silence|muet|chut|plus un bruit|plus de son)","passe en (mode |)silencieux"],
    'unmute':["(remets|rallume|réactive|rétablis|redonne) le (son|volume)","(remets|rends)-moi le son","enlève (la sourdine|le mode silencieux|le muet)","je veux (réentendre|de nouveau) le son","annule la sourdine"],
    'play':["(mets|lance|joue|balance|envoie) (de la|la|un peu de|ma) (musique|playlist)","(mets|joue|lance)-moi (de la|un peu de|une petite) (musique|chanson)","(relance|reprends|continue|remets) (la|ma) (musique|lecture|chanson)","(reprends|continue|lecture|play)","un peu de musique","je veux (écouter|entendre) (de la|un peu de) musique","joue (quelque chose|un truc|une chanson)"],
    'pause':["(mets|mettre) (la musique|la chanson|ça|le morceau|) en pause","(arrête|stoppe|coupe|éteins) (la|cette|ma) (musique|chanson|lecture)","pause (la musique|stp|)","arrête (de jouer|le morceau)","(stop|plus de|assez de) (la |)musique","met pause","suspends la lecture"],
    'next':["(chanson|musique|morceau|titre|piste) (suivante|suivant|d'après)","(passe|saute|zappe) (à la suivante|cette chanson|cette musique|celle-là|la chanson|à la chanson suivante|au morceau suivant|au suivant|ce morceau)","(la suivante|le suivant|au suivant|suivante|suivant)","change (de|la) (musique|chanson|morceau|titre)","j'aime pas (cette chanson|cette musique|ce morceau)(, passe|, change|)","mets (la suivante|une autre chanson|autre chose|une autre musique)"],
    'back':["(chanson|musique|morceau|titre|piste) (précédente|précédent|d'avant)","(reviens|retourne) (à la chanson précédente|en arrière|à celle d'avant|au morceau d'avant|à la précédente)","(remets|rejoue|repasse) (la chanson d'avant|la précédente|celle d'avant|la dernière chanson|le morceau précédent)","la (précédente|dernière chanson)","c'était (bien|quoi) celle d'avant, remets-la"],
    'shot':["(fais|prends|fais-moi|prends-moi) une (capture|capture d'écran|photo de l'écran|photo de mon écran|capture de l'écran)","(capture|screen|photographie|screenshot) (l'écran|mon écran|)","capture d'écran","(fais|prends) un (screen|screenshot)","tu peux (faire|prendre) une (capture d'écran|capture|photo de l'écran)","immortalise mon écran"],
    'desktop':["(montre|affiche|fais voir)(-moi|) (le|mon) bureau","(réduis|minimise|cache|ferme|range|planque) (tout|toutes les fenêtres|toutes mes fenêtres|les fenêtres|mes fenêtres|tout ça)","je veux voir (le|mon) bureau","(vire|dégage|enlève) (toutes|) (ces|les|mes) fenêtres","retour au bureau"],
    'lock':[f"(verrouille|bloque|ferme) (ma session|la session|{pc_f})","verrouille","(mets|passe) (le pc|l'ordi) en mode verrouillé",f"je (pars|m'en vais|sors|reviens), verrouille {pc_f}","verrouille tout","ferme ma session à clé"],
    'report':["(comment va|comment se porte|dans quel état est) (le pc|mon pc|l'ordi|mon ordi|l'ordinateur|mon ordinateur)",f"(vérifie|contrôle|check|analyse|inspecte) (mon pc|le pc|mon ordi|l'ordinateur)","(il me reste|il reste|j'ai) combien de (batterie|place|stockage|mémoire|ram|place sur le disque)","combien (de batterie|de place|d'espace|de ram|de mémoire) (il me reste|il reste|j'ai|reste-t-il)","(quel est|c'est quoi) (le niveau de batterie|l'état du pc|l'état de la batterie)","(mon|le) (pc|ordi|ordinateur|portable) (rame|est lent|est super lent|est trop lent|bug|chauffe|est bizarre|souffle|galère)(| aujourd'hui| depuis ce matin| grave)","pourquoi (mon|le) (pc|ordi|ordinateur) (rame|est lent|est si lent|chauffe|souffle|est aussi lent)","qu'est-ce qui (prend|mange|bouffe|utilise|consomme) (ma|toute la|toute ma|autant de|la) (ram|mémoire|batterie|puissance)","(libère|nettoie|vide|récupère) (de la|la|un peu de|ma) (mémoire|ram)","(ferme|vire|arrête) (les applis|les applications|les programmes|ce) (inutiles|en arrière-plan|que je n'utilise pas|qui ne servent à rien)","qu'est-ce qui tourne (en arrière-plan|en ce moment|sur mon pc)","(batterie|la batterie|mémoire|état du pc)","mon disque est (plein|presque plein) (ou pas|)"],
    'party':["(danse|danse un peu|danse pour moi|fais une danse|fais-moi une danse|bouge ton corps)","(on fait|faisons|c'est|fais) la fête","(fête|teuf|party)","(j'ai réussi|j'ai eu mon examen|j'ai gagné|on a gagné|j'ai eu le job)(| !|, on fête ça|, youpi)","(youpi|hourra|champagne)","fête ça avec moi"],
    'remind':[f"(rappelle|rappel|fais|rappelles)-moi (de|d'|) {x(t)} {when(fr)}".replace("fais-moi","fais-moi penser à"),f"rappelle-moi (de|d') {x(t)} {when(fr)}",f"rappelle-moi {when(fr)} (de|d') {x(t)}",f"{when(fr)}, rappelle-moi (de|d') {x(t)}",f"{when(fr)} rappelle-moi {x(th)}",f"rappelle-moi {x(th)} {when(fr)}",f"rappelle-moi (de|d') {x(t)}",f"(fais-moi penser|pense à me rappeler|n'oublie pas de me rappeler) (à|de|d') {x(t)} {when(fr)}",f"(préviens|avertis|alerte)-moi {when(fr)} (pour|de) {x(t)}",f"(préviens|avertis)-moi {when(fr)} (pour|de) {x(th)}",f"(mets|crée|ajoute|programme|fais) un rappel (pour|:|de) {x(t)} {when(fr)}",f"(mets|crée|ajoute) un rappel {when(fr)} (pour|:) {x(t)}",f"(mets|crée) un rappel (pour|:) {x(th)} {when(fr)}",f"je dois {x(t)} {when(fr)}, (rappelle-le-moi|rappelle-moi|n'oublie pas)",f"il faut que je pense à {x(t)} {when(fr)}",f"tu peux me rappeler (de|d') {x(t)} {when(fr)}",f"me laisse pas oublier (de|d') {x(t)} {when(fr)}",f"rappel : {x(t)} {when(fr)}"],
    'note':[f"(retiens|souviens-toi|note|rappelle-toi|garde en tête|n'oublie pas|mémorise) que {x(fact(fr))}",f"(note|écris|prends note|mémorise|retiens|garde) (ça |ceci |)(:|) {x(fact(fr))}",f"note : {x(t)}",f"(prends|fais|ajoute|crée) une note (:|) {x(R.choice([fact(fr),t]))}",f"ajoute {x(R.choice([t,R.choice(OFR)]))} à (ma liste|mes notes|la liste)",f"(je veux que tu retiennes|tu peux retenir|tu peux noter|à retenir) (que|:) {x(fact(fr))}",f"pour info {x(fact(fr))}, retiens-le"],
    'notes':["(montre|affiche|lis|donne)(-moi|) (mes|les) (notes|rappels|tâches|rendez-vous|trucs à faire)","(qu'est-ce que|c'est quoi ce que) j'ai (demain|aujourd'hui|ce soir|cette semaine|lundi|de prévu|à faire|de prévu demain|à faire aujourd'hui|noté)","(j'ai|est-ce que j'ai) (quelque chose|un truc|des rendez-vous|un rendez-vous|des rappels) (demain|aujourd'hui|cette semaine|de prévu|ce week-end|vendredi)","(quels sont|c'est quoi) mes (rappels|rendez-vous|notes|tâches|plans)( pour demain|)","(ma liste|mes notes|mes rappels|mon agenda|mon planning)","(qu'est-ce que|de quoi) tu (te souviens|as retenu|as noté)","tu as noté quoi","j'ai quoi (demain|aujourd'hui|cette semaine|à faire|ce soir)","(quoi de|il y a quoi) prévu (demain|aujourd'hui|cette semaine)"],
    'note_done':[f"(c'est fait|c'est bon|voilà|ok), j'ai {x(part(fr))}",f"j'ai (déjà |fini de |){x(part(fr))}",f"(enlève|retire|raye|supprime|efface) {x(R.choice([t,th,R.choice(OFR)]))} de (ma liste|mes notes|mes rappels|la liste)",f"(oublie|annule|supprime) le rappel (pour|de|:) {x(R.choice([t,th]))}",f"plus besoin de me rappeler (de|d'|) {x(R.choice([t,th]))}",f"{x(R.choice([t,th]))}, c'est fait",f"(coche|marque) {x(R.choice([t,th]))} (comme fait|)"],
    'hello':["(salut|coucou|bonjour|bonsoir|hey|yo|wesh|re|hello|kikou)(| momo| toi| mon petit| mon grand| mon ami| petit panda| tout le monde)","(salut|coucou) (ça roule|la forme)","(me revoilà|je suis là|je suis de retour|tu es là|t'es là)"],
    'howareyou':["(ça va|comment ça va|tu vas bien|comment tu vas|comment vas-tu|la forme|ça roule|tout va bien|quoi de neuf|ça gaze|tu te sens bien)(| momo| toi| aujourd'hui| mon petit| ce matin)","(et toi|et toi ça va)","tu (as passé une bonne journée|as bien dormi|es fatigué|as faim)"],
    'thanks':["(merci|merci beaucoup|merci bien|mille mercis|je te remercie|merci infiniment|cimer)(| momo| mon petit| à toi| mon ami| pour ton aide| c'est gentil)","(super|parfait|génial|nickel|top), merci","c'est (gentil|sympa|cool), merci"],
    'bye':["(au revoir|à plus|à plus tard|à bientôt|à demain|salut à plus|ciao|bye|à toute|à tout à l'heure|bonne journée|bonne soirée|adieu)(| momo| mon petit| toi)","je (m'en vais|pars|file|dois y aller|te laisse)(| à plus| bye| momo)"],
    'night':["(bonne nuit|dors bien|fais de beaux rêves|bon dodo)(| momo| mon petit| à demain)","je vais (me coucher|dormir|au lit)(| momo|, bonne nuit)"],
    'who':["(tu es qui|qui es-tu|t'es qui|t'es quoi|tu es quoi|qu'est-ce que tu es)(| toi| momo| au juste| exactement)","(comment tu t'appelles|c'est quoi ton nom|quel est ton nom|ton nom c'est quoi)","(qui t'a créé|qui t'a fait|qui t'a fabriqué|tu viens d'où)","(présente-toi|parle-moi de toi|raconte-moi qui tu es)","(tu es|t'es) (une ia|un robot|un vrai panda|un renard|un humain|vivant|réel|un chat)","tu as quel âge"],
    'can':["(tu sais|tu peux) faire quoi(| pour moi| momo)","(qu'est-ce que|que) (tu sais|tu peux|sais-tu|peux-tu) faire(| pour moi|)","(aide|aide-moi|à l'aide|j'ai besoin d'aide|besoin d'aide)","(comment tu marches|comment ça marche|comment je t'utilise|tu sers à quoi|à quoi tu sers)","(montre-moi|dis-moi) (ce que tu sais faire|tes pouvoirs|tes fonctions)","(quelles sont tes|tes) (fonctions|commandes|capacités)","comment tu peux m'aider"],
    'joke':["(raconte|dis)(-moi|) (une|encore une|une autre) (blague|histoire drôle|bêtise)","(fais-moi rire|une blague|encore une|dis un truc drôle|sois drôle|t'as une blague|tu connais une blague)"],
    'time':["(quelle heure est-il|il est quelle heure|quelle heure il est|l'heure|c'est quelle heure|t'as l'heure|tu as l'heure|donne-moi l'heure|dis-moi l'heure)(| momo| stp| s'il te plaît| maintenant)"],
    'date':["(quel jour on est|on est quel jour|quelle est la date|c'est quoi la date|on est le combien|quel jour sommes-nous|la date|on est quelle date|la date d'aujourd'hui)(| momo| aujourd'hui| stp| déjà)","on est (lundi|mardi|quel mois|en quelle année|vendredi) (ou pas|)"],
    'love':["(je t'aime|je t'adore|t'es mignon|t'es trop mignon|tu es adorable|t'es le meilleur|tu es génial|t'es trop fort|t'es chou|t'es beau|tu es le plus beau|bravo|bien joué|bon travail|câlin|bisous|gros câlin|t'es super)(| momo| mon petit| toi| mon panda)"],
    'insult':["(t'es nul|t'es bête|tu sers à rien|t'es con|tu m'énerves|t'es moche|ta gueule|ferme-la|tais-toi|je te déteste|t'es inutile|t'es stupide|idiot|imbécile|tu fais rien de bien|t'es pas malin)(| momo| toi| sérieux)"],
    'sad':["je (suis|me sens) (triste|mal|déprimé|seul|pas bien|nul|stressé|fatigué|épuisé|au bout du rouleau|très triste)(| aujourd'hui| en ce moment| ce soir| momo)","(j'ai passé une mauvaise journée|j'ai envie de pleurer|ça va pas|ça va pas trop|j'ai le cafard|j'ai raté mon examen|j'ai perdu mon chien|personne ne m'aime|j'en peux plus|dure journée)"],
    'bored':["(je m'ennuie|je m'emmerde|je sais pas quoi faire|j'ai rien à faire|c'est long|on fait quoi|je m'ennuie grave|occupe-moi|distrais-moi|trop d'ennui)(| momo| aujourd'hui| là)"],
    'weather':["(quel temps|il fait quel temps|il fait beau|la météo|c'est quoi la météo|quelle est la météo|donne-moi la météo|il fait froid|il fait combien dehors)(| fait-il| dehors| aujourd'hui| demain| à paris| ce week-end)","(il va|est-ce qu'il va|va-t-il) (pleuvoir|neiger|faire beau|faire chaud|faire froid)(| demain| aujourd'hui| ce soir| ce week-end)","(je prends|j'ai besoin d') un (parapluie|manteau)(| aujourd'hui| demain)"],
    'plan':plans(fr)}
    return {
    'switch_on':[f"(turn on|switch on|enable|activate|put on) {rad}",f"turn {rad} (on|back on)",f"(can you|could you) turn on {rad}",f"{rad} on",f"i need {rad} on"],
    'switch_off':[f"(turn off|switch off|disable|deactivate|kill|cut) {rad}",f"turn {rad} off",f"(can you|could you) turn off {rad}",f"{rad} off"],
    'connect':[f"(connect|reconnect|pair|hook up) (to |){dev}",f"connect to {dev}",f"(can you|could you) connect {dev}",f"(play the sound|put the sound|send the sound) (on|through|to) {dev}",f"i want to listen (on|with) {dev}",f"use {dev}"],
    'disconnect':[f"(disconnect|unpair|unplug) {dev}",f"(can you|could you) disconnect {dev}",f"stop using {dev}"],
    'left':[f"(put|move|snap|place|dock|stick) {wn} (on|to) the left(| side| half| of the screen)",f"{wn} on the left",f"snap {wn} left"],
    'right':[f"(put|move|snap|place|dock|stick) {wn} (on|to) the right(| side| half| of the screen)",f"{wn} on the right",f"snap {wn} right"],
    'tile':[f"(put|show|place|open|arrange) {A()} and {A()} side by side",f"{A()} and {A()} side by side",f"split the screen (between|with) {A()} and {A()}",f"(put|show|place) {A()} next to {A()}",f"{A()} on the left and {A()} on the right",f"tile {A()} and {A()}"],
    'big':[f"(maximize|maximise|enlarge|expand) {wn}",f"make {wn} (full screen|fullscreen|bigger|big)",f"(put|set) {wn} (in|to) full screen",f"{wn} full screen"],
    'small':[f"(minimize|minimise|hide) {wn}",f"(put|send) {wn} (away|to the taskbar|in the taskbar)",f"get {wn} out of the way"],
    'front':[f"(switch|go|jump|change) (to|back to|over to) {A()}",f"(bring|get) {A()} (up|to the front|forward|back up)",f"bring up {A()}",f"show me {A()}, (it's hidden|i can't see it)",f"focus (on |){A()}"],
    'play_it':[f"play {sg}",f"play (me |)(the song |the track |){sg}",f"(put on|throw on) {sg}",f"i (want to|wanna) (hear|listen to) {sg}",f"(can you|could you) play {sg}",f"(let's play|i want to play|i wanna play|start the game|launch the game|run the game) {gm}",f"put {sg} on"],
    'change_note':[f"(move|push|change|reschedule|shift|postpone|delay) (my|the) reminder (to|about|for) {x(t)} to {wq}",f"(move|push|change|reschedule|shift|postpone) {x(th)} to {wq}",f"(move|push|reschedule|postpone) {x(th)} {wq}",f"remind me (instead|rather) {wq} to {x(t)}",f"actually {x(th)} is {wq}",f"make (the|my) reminder (about|to) {x(t)} {wq} instead"],
    'close':[f"(close|quit|exit|kill|shut|stop|end|shut down) {ap}",f"(close|quit|exit) (the app|the program|the window|the application) {ap}",f"(close|quit|exit) (the |my |){ap} (window|app|program)",f"(can you|could you|please|go ahead and) (close|quit|shut|exit) {ap}",f"(i'm done with|i am finished with|i don't need) {ap}(, close it| anymore, close it| any more, quit it)",f"get rid of the {ap} window",f"(close|quit|exit|shut) {R.choice(['<I:this window>','<I:it>','<I:this app>','<I:the window>','<I:that window>','<I:this program>','<I:that app>','<I:this>'])}"],
    'web':[f"(search|look) (the web|google|online|the internet|youtube|the net) for {q}",f"(google|search for|look up) {q} (online|on google|on the web|on the internet|on youtube)",f"google {q}",f"look up {q}",f"(do|run) a (google|web) search (for|on|about) {q}",f"(can you|could you) (google|look up|search the web for) {q}",f"(search|find) (me |){q} on (the web|the internet|google|youtube)",f"look {q} up (online|on google|)"],
    'brighter':["(turn up|raise|increase|bump up) (the |my |)(brightness|screen brightness)(| a bit| a little| please)","turn the (brightness|screen) up(| a bit)","(make|get) (the|my) screen (brighter|a bit brighter|lighter|a little brighter)","(brighter|brighter screen|more brightness|brightness up|brighten the screen|brighten my screen|brighten it)","(the|my) screen is (too|way too|so) (dark|dim)","i can(not|'t) see (the|my) screen(|, it's too dark)"],
    'dimmer':["(turn down|lower|decrease|reduce) (the |my |)(brightness|screen brightness)(| a bit| a little| please)","turn the (brightness|screen) down(| a bit)","(make|get) (the|my) screen (darker|dimmer|less bright|a bit darker|a little dimmer)","(dimmer|darker screen|less brightness|brightness down|dim the screen|dim my screen|dim it)","(the|my) screen is (too|way too|so) bright","(the|my) screen (hurts|is burning|is killing) my eyes"],
    'brightness':[f"(set|put|turn|change) (the |my |)(brightness|screen brightness) (to|at|up to|down to) {n}(| %|%| percent)",f"brightness (to |at |){n}(| %|%| percent)",f"(screen|the screen) (at|to) {n} percent"],
    'shutdown':[f"(turn off|shut down|shutdown|power off|switch off|power down) {pc}",f"(turn|shut|switch|power) {pc} (off|down)","(shut down|shutdown|power off|shut everything down|turn everything off)",f"(can you|could you) (shut down|turn off) {pc}","i'm going to bed, (shut down|turn off) (the|my) (pc|computer|laptop)"],
    'restart':[f"(restart|reboot|relaunch) {pc}",f"(can you|could you) (restart|reboot) {pc}","(restart|reboot|do a restart|do a reboot)",f"turn {pc} off and on(| again)",f"(give {pc} a (restart|reboot)|{pc} needs a (restart|reboot))"],
    'sleep':[f"put {pc} to sleep",f"(make {pc} sleep|send {pc} to sleep|let {pc} sleep)","(sleep mode|go to sleep mode|standby|enter sleep mode|hibernate)",f"(sleep|suspend|hibernate) {pc}",f"put {pc} (in|into) (sleep|standby|sleep mode)"],
    'empty_bin':["(empty|clear|clean|clean out|purge) (the|my) (recycle bin|bin|trash|trash can|rubbish bin|recycling bin)","(can you|could you) (empty|clear) (the|my) (bin|trash|recycle bin)","(delete|remove|erase) everything (in|from) the (bin|trash|recycle bin)","(the|my) (bin|trash|recycle bin) is full(, empty it|)","empty (trash|bin|recycle bin)"],
    'dark':["(turn on|enable|activate|switch to|use|go to|set|go) (dark mode|the dark theme|night mode|dark theme)","(dark mode|dark theme|night mode)(| on| please)","(make|turn) (everything|windows|my pc|the pc) dark","turn (dark mode|the dark theme) on","(turn off|disable) (light mode|the light theme)"],
    'light':["(turn on|enable|activate|switch to|use|go back to|set|go) (light mode|the light theme|day mode|light theme)","(light mode|light theme|day mode)(| on| please)","(turn off|disable|leave) (dark mode|the dark theme|night mode)","turn (dark mode|night mode) off"],
    'tidy':[f"(tidy|tidy up|clean|clean up|sort|sort out|organize|organise|arrange|declutter|straighten up) {F}",f"{F} is (a mess|messy|a disaster|so cluttered|chaos), (clean it up|sort it|tidy it|do something|can you clean it|help)",f"(sort|organize|tidy|group) (the |all the |my |)(files|stuff|things) (in|on) {F}(| by type| by kind)",f"(can|could) you (tidy|clean|sort|organize) {F} (up|out|for me|)",f"put {F} in order",f"make {F} (tidy|clean|neat)",f"(tidy|clean) up the mess (in|on) {F}"],
    'timer':[f"(set|start|put|make|give me|run|begin) (a|the|me a|) (timer|countdown|stopwatch) (for|of|) {D}",f"(set|start) a {D} (timer|countdown)",f"(timer|countdown) (for|of|) {D}",f"{D} timer",f"(count|count down) {D}",f"(wake|buzz|ping|beep|ring) me (up |)in {D}",f"(tell|let) me (know |)when {D} (are up|is up|have passed|has passed)",f"time {D} (for me|)",f"ring in {D}"],
    'no_timer':["(cancel|stop|end|remove|kill|clear|turn off|delete|forget) (the|my|that|this) (timer|countdown|stopwatch|timers)","no more timer","(i don't need|don't need) the timer (anymore|any more)","never mind the timer"],
    'volume':[f"(set|put|turn|change|bring|adjust|get) (the |my |)(volume|sound|audio) (to|at|up to|down to) {n}(| %|%| percent)",f"(volume|sound) (to|at|) {n}(| %|%| percent)",f"i want the (volume|sound) at {n}",f"{n}(%| percent) (volume|sound)",f"make it {n}(%| percent) loud"],
    'louder':["(turn|crank|pump|bring) (it|the volume|the sound|the music|that) up(| a bit| a little| please| more| some)","(turn|crank|pump) up (the |)(volume|sound|music|it)","(raise|increase|boost|up) the (volume|sound)(| a bit| a little)","(louder|a bit louder|a little louder|much louder|way louder|make it louder|make this louder|play it louder)","(i can't|i can barely|can't) hear (it|anything|a thing|the music|this|you|the video)","(it's|it is|the sound is|the music is|the volume is) (too quiet|too low|not loud enough|so quiet)","more (volume|sound)","volume up"],
    'softer':["(turn|bring|tone) (it|the volume|the sound|the music|that) down(| a bit| a little| please| more| some)","turn down (the |)(volume|sound|music|it)","(reduce|decrease|lower|drop|cut) the (volume|sound|noise)(| a bit| a little)","(quieter|softer|a bit quieter|a little quieter|much quieter|make it quieter|not so loud|keep it down)","(it's|it is|the sound is|the music is|that's|this is) (way |much |a bit |)(too loud|so loud|very loud)","less (volume|sound|noise)","volume down","(my ears hurt|you're hurting my ears)"],
    'mute':["(mute|silence|shush|quiet) (|the pc|the computer|the sound|everything|my pc|it|this|the laptop|all)","(turn|switch|shut) (off the|the|off all) (sound|audio|volume)(| off| completely)","(turn|switch|shut) the (sound|audio) off","(cut|kill|stop) (the|all) (sound|audio|noise)","no (sound|more sound|more noise)","(go|be) (silent|quiet|mute)","i want (silence|no sound)"],
    'unmute':["unmute(| it| the pc| the computer| the sound| please)","(turn|switch|bring|put|get) the (sound|audio|volume) (back|back on|on|on again)","(i want|give me|restore) (the|my) (sound|audio) back","(sound|audio) (on|back on)","(take|get) (it|the pc) off mute","undo mute","turn (back |)on the sound"],
    'play':["(play|start|put on|turn on|throw on|blast) (some|the|my|a bit of|a little|) (music|songs|tunes|playlist|beats)","(put|turn) (some|the|my) (music|tunes|songs) on","(resume|continue|unpause|keep playing|restart|start) (|the music|the song|my music|playing|it|playback)","play (something|a song|it again|it)","(music|music please|some music|play)","i want (to hear|to listen to|) (some |)(music|a song)","let's (hear|have) (some music|a song)"],
    'pause':["(pause|stop|halt|hold|freeze) (the |this |my |that |)(music|song|track|playback|tune|playlist)","(pause|stop) (playing|it|this|that)(| for a second| for now| please)","(turn|switch) (off the music|the music off)","no more music","(shut|cut) the music(| off)","(pause|hold on|stop there)","that's enough music"],
    'next':[f"(next|skip|skip to the next|go to the next|play the next|switch to the next|move to the next) {song_e}",f"skip (this|the|that) {song_e}","(skip|next|skip it|next please|next one please)","(i don't like|i hate|not a fan of|i'm tired of|boring) (this|that) (song|track|one|music|tune)(|, next|, skip|, skip it|, change it)","(change|switch) (the|this) (song|track|music|tune)","(play|put on) (something else|another song|another one|a different song)"],
    'back':[f"(previous|last|go back to the last|go back to the previous|play the previous|back to the previous) (song|track|one)","(go back|back|rewind) (a song|one song|one track|a track|to the last one)","(play|put) (that|the last|the previous) (last |)(one|song|track) (again|back on|one more time)","what was that (song|one), go back","i liked (that|the last|the previous) (one|song), (go back|play it again)","replay the (last|previous) (song|track|one)"],
    'shot':["(take|grab|get|make|snap|do|save) (a|me a|another) (screenshot|screen shot|screen capture|screen grab|screencap)(| please| of this| of my screen| now)","(take|snap|grab) a (picture|photo|shot|pic) of (my|the|this) (screen|desktop|display)","(capture|screenshot|photograph) (the|my|this|) (screen|display|window|)","(screenshot|screen capture|printscreen|print screen)","(save|keep) what's on (my|the) screen"],
    'desktop':["(show|show me|reveal|go to|take me to|back to) (the|my) desktop","(minimize|minimise|hide|close|clear|collapse|put away) (everything|all windows|all the windows|all my windows|all of these windows|every window|all of it|the windows)","(get|move) (all |)(these|the|my) windows out of (the|my) way","i want to see (my|the) desktop","clear (my|the) screen","(too many windows|there are too many windows), (hide them|clear them|minimize them)"],
    'lock':[f"(lock|lock up|secure) (the|my|this) {pc_e}","lock (it|up|everything|windows|my session|the session|now)(| please)","lock",f"i'm (leaving|going out|off|stepping away|going for lunch), lock (the|my) {pc_e}",f"(put|set) (the|my) {pc_e} (to|on) lock"],
    'report':["(how is|how's|how are things with|what's the state of|how healthy is) (the|my|this) (computer|pc|laptop|machine|battery)(| doing| feeling| today)","is (my|the|this) (computer|pc|laptop|machine) (ok|okay|fine|healthy|doing ok|doing well|alright)","(check|check on|check up on|inspect|scan|examine|analyze) (my|the|this) (computer|pc|laptop|machine|system|battery)","how much (battery|space|storage|memory|ram|disk space|disk) (is left|do i have|do i have left|is free|am i using|is used|is available)","(what is|what's|which app is|what app is|which programs are) (eating|using|taking|hogging|consuming|slowing) (up |)(all |)(my|the|all my|so much|this much) (memory|ram|cpu|battery|processor|pc|computer)","why (is|is my|is this|is the) (|computer |pc |laptop |machine )(so slow|slow|lagging|so hot|so loud|running slow|this slow|freezing|acting up)(| today| again| right now)","(my|the|this) (computer|pc|laptop|machine) (is|feels|is being) (slow|so slow|really slow|lagging|hot|noisy|laggy|acting weird|freezing)(| today| again| lately)","(free|free up|clear|clean|release) (some |up |the |my |up some |)(memory|ram)","(close|stop|kill|shut down) (the |all |all the |)(apps|programs|background apps|things|processes) (i'm not using|i don't use|i don't need|running in the background|in the background|that i don't use)","what('s| is) running (in the background|right now|on my pc|)","(battery|battery level|memory|system status|pc status|disk space)","am i (running out of|low on) (battery|space|memory|storage)"],
    'party':["(let's|lets|time to|we should) (party|celebrate|dance)","(dance|dance for me|do a dance|show me your moves|do a little dance|bust a move|dance with me)(| momo| please|)","(party|party time|woohoo|yay|hooray|hurray)","(i passed|i won|we won|i got the job|i did it|i finished my exams|i passed my exam)(|, let's celebrate|!|, party time)","celebrate with me"],
    'remind':[f"remind me to {x(t)} {when(fr)}",f"remind me to {x(t)} {when(fr)}",f"remind me {when(fr)} to {x(t)}",f"{when(fr)} remind me to {x(t)}",f"{when(fr)}, remind me (about|of) {x(th)}",f"remind me (about|of) {x(th)} {when(fr)}",f"remind me to {x(t)}",f"remind me (about|of) {x(th)}",f"(don't let me forget|don't forget to remind me|make sure i remember|make sure i don't forget) to {x(t)} {when(fr)}",f"(set|create|add|make|put) a reminder (to|:) {x(t)} {when(fr)}",f"(set|create|add) a reminder (for|about) {x(th)} {when(fr)}",f"(set|create|add) a reminder {when(fr)} to {x(t)}",f"(tell|alert|ping|notify|nudge) me {when(fr)} to {x(t)}",f"(tell|alert|ping|notify) me to {x(t)} {when(fr)}",f"i (need|have) to {x(t)} {when(fr)}, (remind me|don't let me forget)",f"i (must|need to|have to) remember to {x(t)} {when(fr)}",f"could you remind me to {x(t)} {when(fr)}",f"reminder: {x(t)} {when(fr)}",f"wake me {when(fr)} to {x(t)}"],
    'note':[f"(remember|note|keep in mind|don't forget|make a note|note down|memorize) that {x(fact(fr))}",f"(note|remember|write down|write this down|note this|note this down|jot down|remember this|keep this)(:|) {x(fact(fr))}",f"note: {x(t)}",f"(take|make|add|create|save) a note(:|) {x(R.choice([fact(fr),t]))}",f"(add|put) {x(R.choice([t,R.choice(OBJ)]))} (to|on) (my list|my notes|the list|my to do list|the shopping list)",f"(i want you to|can you|please) remember (that |){x(fact(fr))}",f"for the record {x(fact(fr))}, remember that",f"just so you know, {x(fact(fr))}, keep it in mind"],
    'notes':["(show|show me|read|read me|list|give me|open) (my|all my|the) (notes|reminders|to do list|todos|appointments|tasks|list|plans)","what (do i have|have i got|is there) (tomorrow|today|tonight|this week|on monday|to do|to do today|planned|planned tomorrow|coming up|on friday|next)","what's (on my list|on my agenda|on my schedule|planned|planned for tomorrow|coming up|on today|on tomorrow|next|my schedule|on my calendar|on for tomorrow)","(do i have|have i got|is there) (anything|something|any plans|any meetings|any reminders|an appointment|any appointments) (tomorrow|today|this week|tonight|planned|on friday|this weekend|coming up)","(my notes|my reminders|my list|my schedule|my agenda)","what (did i ask you to remember|do you remember|have you noted|did you write down|did i tell you to remember)","am i (free|busy) (tomorrow|today|on friday|this weekend|tonight)"],
    'note_done':[f"i (already |just |finally |have already |){x(part(fr))}",f"i('m| am) done with {x(th)}",f"done with {x(th)}",f"(done|ok|okay|all done), i {x(part(fr))}",f"(you can |please |)(remove|take|cross|delete|scratch) {x(R.choice([t,th,R.choice(OBJ)]))} (from|off) (my|the) (list|notes|reminders|to do list)",f"(cancel|delete|remove|forget) the reminder (to|about|for) {x(R.choice([t,th]))}",f"(mark|check off|tick off) {x(R.choice([t,th]))} (as done|)",f"{x(R.choice([t,th]))} is done",f"you don't need to remind me (to|about) {x(R.choice([t,th]))} (anymore|)",f"i (don't need to|no longer need to|don't have to) {x(t)} (anymore|any more)"],
    'hello':["(hi|hey|hello|yo|hiya|howdy|sup|heya|good morning|good afternoon|good evening|morning)(| momo| there| buddy| little guy| my friend| little panda| you| everyone)","(i'm back|i'm here|i'm home|you there|are you there|anybody home)(| momo)"],
    'howareyou':["(how are you|how's it going|how are you doing|how do you feel|what's up|how have you been|are you ok|are you okay|are you alright|you good|how was your day|how's life|are you happy|how are things)(| momo| today| buddy| little one| doing)","(what are you doing|what are you up to|did you sleep well|are you tired|are you hungry|and you)(| momo| now)"],
    'thanks':["(thanks|thank you|thank you very much|thanks a lot|thx|ty|many thanks|thanks so much|cheers|much appreciated)(| momo| buddy| little guy| my friend| for that| for your help| for helping)","(great|perfect|awesome|nice|cool|lovely), (thanks|thank you)","(i appreciate it|that was helpful|you helped a lot)"],
    'bye':["(bye|goodbye|see you|see you later|see ya|later|bye bye|talk to you later|have a good day|catch you later|see you tomorrow|take care|cya)(| momo| buddy| little guy| my friend)","i('m| am) (leaving|going|heading out|off|out)(| now| bye| momo| see you later)","(gotta go|i have to go|i must go)(| bye| momo)"],
    'night':["(good night|goodnight|night night|sleep well|sweet dreams|nighty night)(| momo| buddy| little guy| my friend)","i('m| am) going (to bed|to sleep)(| momo|, good night| now)","time for bed"],
    'who':["(who are you|what are you|what's your name|who is momo|who is this|what is your name|what kind of animal are you|what should i call you)(| exactly| really| anyway)","(who made you|who created you|who built you|where do you come from|where are you from|how old are you|when were you born)","(tell me about yourself|introduce yourself)","are you (an ai|a robot|real|a red panda|a fox|human|alive|a bot|chatgpt|a cat|a computer program|a raccoon)"],
    'can':["(what can you do|what are you able to do|what do you do|what else can you do|how can you help|what are your features|what are you good at)(| for me| momo| exactly| me)","(help|help me|i need help|i need some help|can you help me|please help)","(how do i use you|how do you work|how does this work|show me what you can do|list your commands|what commands do you know|what can i ask you|what can i say)"],
    'joke':["(tell|give) me (a|another|one more|a good|a funny) (joke|story|one)","(tell me something funny|make me laugh|joke|a joke please|say something funny|do you know any jokes|got any jokes|be funny|another one|know a joke|cheer me up with a joke)"],
    'time':["(what time is it|what's the time|the time|do you have the time|tell me the time|time please|what is the time|current time|how late is it)(| momo| now| please| right now)"],
    'date':["(what day is it|what's the date|what is today's date|what's today's date|which day is it|what day is today|today's date|the date|what month is it|what year is it|what date is it)(| momo| today| please| again)"],
    'love':["(i love you|you're cute|you are so cute|you're the best|you're adorable|i like you|you're amazing|good boy|good job|well done|you're awesome|you're so smart|cutie|give me a hug|you're my best friend|nice work|hugs|you're great|you look good)(| momo| buddy| little guy| today)"],
    'insult':["(you're stupid|you are useless|you suck|i hate you|shut up|you're dumb|you're annoying|you're ugly|idiot|stupid|go away|you're the worst|you never understand|you're so slow|dumb panda|you are an idiot|leave me alone|bad momo|useless)(| momo| panda| seriously)"],
    'sad':["i (feel|am|'m feeling|am feeling|feel so) (sad|down|lonely|depressed|bad|terrible|stressed|anxious|tired|exhausted|awful|blue|overwhelmed|unhappy)(| today| right now| lately| momo| tonight)","(i had a bad day|i want to cry|i'm not okay|i failed my exam|nobody likes me|my dog died|i miss my friends|today was awful|i can't take it anymore|rough day|i got fired|i broke up with my girlfriend)"],
    'bored':["(i'm bored|i am so bored|so bored|i have nothing to do|there's nothing to do|entertain me|what should i do|boring day|i'm dying of boredom|amuse me|keep me busy|this is boring)(| momo| today| right now| help)"],
    'weather':["(what's the weather|how's the weather|what is the weather like|weather|the weather|weather forecast|is it cold|is it hot|is it sunny|what's the temperature|how cold is it|how hot is it)(| outside| today| tomorrow| in paris| this weekend| like today)","(is it going to|will it|is it gonna) (rain|snow|be sunny|be hot|be cold|be windy)(| tomorrow| today| tonight| this weekend| later)","(do i need|should i take) (an umbrella|a jacket|a coat)(| today| tomorrow| outside)"],
    'plan':plans(fr)}

PART_EN=["called {w}","paid the rent","paid the bills","bought {o}","sent the {n}","finished the {n}","watered the plants","took my medicine","emailed {w}","booked the hotel","took out the trash","printed the {n}","did the dishes","did the shopping","cleaned the kitchen","fed the cat","walked the dog","submitted the {n}","talked to {w}","picked up {w}"]
PART_FR=["appelé {w}","payé le loyer","payé la facture","acheté {o}","envoyé le {n}","fini le {n}","arrosé les plantes","pris mes médicaments","écrit à {w}","réservé l'hôtel","sorti les poubelles","imprimé le {n}","fait la vaisselle","fait les courses","nettoyé la cuisine","nourri le chat","sorti le chien","rendu le {n}","parlé à {w}"]
def part(fr): return R.choice(PART_FR if fr else PART_EN).format(w=who(fr),o=R.choice(OFR if fr else OBJ),n=noun(fr))
def plans(fr):
    """lines somebody writes you, with a plan in them"""
    w,n=who(fr),noun(fr); p=R.choice(PEOPLE); q=when(fr); x=lambda s:'<X:%s>'%s
    if fr: return [f"{x(R.choice(['rdv','rendez-vous','réunion','dîner','déjeuner','apéro','cours','entretien','visite','match','concert','ciné','anniversaire','examen','call','livraison'])+R.choice(['',' avec '+w,' chez '+w,' '+n,' au bureau',' en salle '+str(R.randint(1,30))]))} {q}",f"{x('on se voit')} {q} (?||)",f"{x('on se retrouve')} {q} {x(R.choice(['à la gare','chez moi','devant le cinéma','au restaurant','au café']))}",f"{x('la réunion est (décalée|déplacée|fixée|prévue|avancée)')} (à|pour|) {q}",f"{x('ton rendez-vous avec '+w+' est confirmé')} (pour|) {q}",f"{x('on mange ensemble')} {q} ?",f"{x('je passe te prendre')} {q}",f"{x('tu viens à la fête de '+p)} {q} ?",f"{x('n’oublie pas '+R.choice(['le '+n,'l’anniversaire de '+p,'la réunion','de rendre le '+n]))} {q}",f"{x('le '+n+' est à rendre')} (pour|) {q}",f"{x('date limite pour le '+n)} : {q}",f"{q} : {x(R.choice(['réunion d’équipe','dentiste','cours de '+n,'rendez-vous '+w,'dîner chez '+p]))}",f"{x('votre '+R.choice(['livraison','colis','vol','train','réservation'])+' est (prévu|prévue|confirmée)')} {q}",f"{x('ok pour')} {q}",f"{x(p+' arrive')} {q}"]
    return [f"{x(R.choice(['dinner','lunch','meeting','call','dentist','doctor','appointment','coffee','drinks','movie','interview','class','exam','gym','party','concert','flight','team sync','review','barbecue','breakfast'])+R.choice(['',' with '+w,' at '+w+chr(39)+'s',' '+n,' in room '+str(R.randint(1,30)),' at the office']))} {q}(?||)",f"{x('see you')} {q}(!||)",f"{x('let’s meet')} {q} {x(R.choice(['at the station','at my place','in front of the cinema','at the cafe','in the lobby']))}",f"{x('the '+n+' meeting is (moved|rescheduled|set|confirmed|pushed) (to|for)')} {q}",f"{x('your '+R.choice(['appointment','booking','reservation','interview','delivery','flight','order'])+R.choice(['',' with '+w])+' is (confirmed|scheduled|booked|due) (for|on|)')} {q}",f"{x('are we still on for')} {q}?",f"{x('can we talk about the '+n)} {q}?",f"{x('i’ll pick you up')} {q}",f"{x('the '+n+' is due')} {q}",f"{x('deadline for the '+n)}: {q}",f"{x('please send me the '+n)} (by|before|) {q}",f"{x('don’t forget '+R.choice([p+chr(39)+'s birthday','the '+n,'the meeting']))} {q}",f"{q}: {x(R.choice(['team meeting','dentist','lunch with '+p,n+' class','call '+w]))}",f"{x(p+' is coming over')} {q}",f"{x('we have to be there')} {q}",f"{x('the match starts')} {q}"]

TOP_EN=["the moon","france","black holes","dinosaurs","bitcoin","love","the ocean","python","photosynthesis","the roman empire","football","coffee","volcanoes","jazz","japan","elephants","electricity","chess","the internet","music","pizza","climate change","the human brain","cars","gravity","my cat","this movie","a pdf file","a folder","a zip file","ram","windows","a keyboard","a screenshot","the volume of a sphere","a reminder"]
TOP_FR=["la lune","la france","les trous noirs","les dinosaures","le bitcoin","l'amour","l'océan","python","la photosynthèse","l'empire romain","le foot","le café","les volcans","le jazz","le japon","les éléphants","l'électricité","les échecs","internet","la musique","la pizza","le climat","le cerveau","les voitures","la gravité","mon chat","ce film","un fichier pdf","un dossier","un fichier zip","la ram","windows","un clavier","une capture d'écran"]
def other(fr):
    n,m,p,w=noun(fr),noun(fr),R.choice(PEOPLE),who(fr); t=R.choice(TOP_FR if fr else TOP_EN); a=R.choice(APPS); nb=lambda:R.randint(2,99); fl=re.sub(r'<.:|>','',item(fr)); ta=task(fr)
    if fr: return R.choice([
    f"(c'est quoi|qu'est-ce que c'est|explique-moi|parle-moi de|tu connais|que penses-tu de|dis-moi tout sur) {t}",f"(comment|pourquoi) (fonctionne|marche|existe) {t}",f"(qui a inventé|qui a découvert|d'où vient) {t}",f"combien (font|fait) {nb()} (fois|plus|moins|x|divisé par) {nb()}",f"(quelle est|c'est quoi) la (capitale|population|taille|langue) (de la france|du japon|du maroc|de l'espagne|du brésil)",
    f"(écris|rédige|invente|compose)(-moi|) (un poème|une histoire|un mail|une chanson|une lettre|un texte) (sur|pour) {R.choice([t,w])}",f"(traduis|corrige|résume) (ça|cette phrase|ce texte|{n}) (en anglais|en espagnol|)",f"(ne|n') (supprime|efface|touche|déplace|ouvre|ferme|renomme|jette) (pas|surtout pas|jamais|plus) (à |){fl}",f"(supprime|efface|déplace|ouvre|renomme) (pas|surtout pas) {fl}",f"ne (fais rien|touche à rien|bouge pas|supprime rien)",
    f"(comment|comment on fait pour|comment est-ce qu'on peut) (zipper|renommer|déplacer|supprimer|ouvrir|copier) un (fichier|dossier)(| sur windows| sur mac)",f"pourquoi (tu as|t'as|as-tu) (supprimé|déplacé|ouvert|fermé|renommé) {fl}",f"j'ai (déménagé|ouvert un restaurant|mis du sucre dans mon café|vu {p} hier|acheté un {n}|perdu mes clés|trouvé un {n} dans la rue|cherché partout)",f"(je crois que|je pense que|j'ai l'impression que) {R.choice([t+' est important',p+' est fâché','il est tard','j’ai oublié quelque chose','c’est compliqué'])}",
    f"(mon frère|ma sœur|{p}|mon chef) (a dit|pense|veut|m'a demandé|vient) (que c'est bien|de venir|un nouveau {n}|quelque chose|demain peut-être)",f"(tu crois que je devrais|est-ce que je devrais|je devrais) (acheter un {n}|renommer mon chat|changer de travail|déménager|appeler {p})",f"(qui a gagné|c'était quand|quel est le score du) (le match|la finale|match)(| hier| ce soir)",f"(tu connais|donne-moi|t'as) une (bonne recette|idée|astuce|suggestion) (de crêpes|de cadeau|de film|pour {w}|de {n})",
    f"(le|ce) {n} (était|est) (déjà là|super|nul|trop long|très cher|sur la table)",f"(quel est|c'est quoi) (ton|le meilleur|ton) {n} (préféré|du monde|)",f"(tu aimes|tu préfères|t'aimes) {t}",f"(les fichiers|les dossiers|les photos|la musique|le volume) (c'est important|ça prend de la place|c'est compliqué|me fatigue)",f"{pseudo()} {pseudo()}(| {pseudo()})",f"{n}",f"{n} {m}",f"(ok|d'accord|bon|hmm|ah|mouais|peut-être|je sais pas|bof|haha|lol|mdr|ah bon|vraiment|pourquoi|comment ça|c'est vrai|exactement|intéressant)",
    f"(je veux|j'aimerais|je voudrais) (manger|dormir|partir en vacances|apprendre le piano|un {n}|être riche)",f"{a} (c'est|est) (nul|bien|lent|cher|une bonne appli)",f"(tu peux|peux-tu) (commander|réserver|m'acheter|cuisiner|conduire|payer) (une pizza|un taxi|un {n}|un vol|le dîner)",f"(envoie|écris|réponds) (un message|un mail|un sms) à {w}",f"(je travaille|je joue|je regarde un film|je mange|je lis) (là|en ce moment|ce soir)",f"(les gens|les chats|les enfants) (sont|font) (bizarres|du bruit|marrants)",
    f"(augmente|monte) (mon salaire|les escaliers)",f"(baisse|coupe) (les prix|la lumière|le chauffage|les cheveux)",f"(allume|éteins) (la lumière|la télé|le chauffage|la cuisine|le four)",f"(combien coûte|c'est combien) (un {n}|une voiture|{t})",f"il faut (que j'y aille|travailler|manger|du temps)(| maintenant)"])
    return R.choice([
    f"(what is|what's|what are|explain|tell me about|describe|what do you think of|do you know) {t}",f"(how does|how do|why does) {t} work",f"(who invented|who discovered|where does the word come from) {t}",f"what's {nb()} (times|plus|minus|x|divided by) {nb()}",f"what is the (capital|population|size|language|flag) of (france|japan|morocco|spain|brazil|canada)",
    f"(write|compose|make up) (me |)(a poem|a story|an email|a song|a letter|an essay) (about|for|to) {R.choice([t,w])}",f"(translate|correct|summarize) (this|this sentence|this text|{n}) (into french|into spanish|for me|)",f"(don't|do not|never|please don't) (delete|touch|move|open|close|rename|remove|throw away) {fl}",f"(don't|do not) (do anything|touch anything|move|delete anything|close anything)",
    f"how (do i|can i|do you|to) (zip|rename|move|delete|open|copy|create|unzip) a (file|folder)(| on windows| on a mac| in python)",f"why did you (delete|move|open|close|rename) {fl}",f"(did|have) you (delete|deleted|move|moved|open|rename) {fl}",f"i (moved to paris|opened a restaurant|put sugar in my coffee|saw {p} yesterday|bought a {n}|lost my keys|found a {n} in the street|copied my homework from {p}|started a new job|closed the window)",f"(i think|i believe|i feel like|i guess) {R.choice([t+' is important',p+' is angry','it is late','i forgot something','it is complicated','you are wrong'])}",
    f"(my brother|my sister|{p}|my boss) (said|thinks|wants|asked me|is coming) (it's fine|to visit|a new {n}|something|to town|maybe)",f"(do you think i should|should i) (buy a {n}|rename my cat|change jobs|move to spain|call {p}|delete my account|open a shop)",f"(who won|when was|what was the score of) the (match|game|final|election)(| last night| yesterday)",f"(do you know|give me|got) a (good recipe|idea|tip|suggestion) for (pancakes|a present|a movie|{w}|dinner)",
    f"(the|that|this) {n} (was|is) (already there|great|terrible|too long|very expensive|on the table|interesting)",f"what is (your|the best|your) (favorite |){n}(| in the world)",f"do you (like|prefer|hate|want|eat) {t}",f"(files|folders|photos|music|the volume|downloads) (are important|take a lot of space|can be confusing|make me tired)",f"{pseudo()} {pseudo()}(| {pseudo()})",f"{n}",f"{n} {m}",f"(ok|okay|well|hmm|ah|maybe|i don't know|meh|haha|lol|oh really|really|why|how come|is that true|exactly|interesting|right|sure thing|whatever|so what)",
    f"i (want|would like) (to eat|to sleep|to go on holiday|to learn the piano|a {n}|to be rich)",f"{a} is (bad|good|slow|expensive|a nice app)",f"can you (order|book|buy|cook|drive|pay for) (a pizza|a taxi|a {n}|a flight|dinner)",f"(send|write|reply to) (a message|an email|a text) to {w}",f"i('m| am) (working|playing|watching a movie|eating|reading)(| now| tonight| right now)",f"(people|cats|kids) are (weird|loud|funny)",
    f"(raise|increase) (my salary|the prices)",f"(turn off|turn on|switch off) the (lights|tv|heating|oven|lamp|kitchen light)",f"(how much is|what does it cost to buy) (a {n}|a car|{t})",f"i (have to|need to) (go|work|eat|think)(| now)",f"i was (thinking|talking|reading) about (the {n}|{t}|{p})",f"(the|my) (folder|file|desktop|music|screen) (was|is) (already there|broken|nice|old)",f"(it|that) (worked|was fun|was weird|didn't work|is what i said)"])

FILES=['move','copy','zip','unzip','rename','new_folder','delete','find','open']
REST=['tidy','timer','no_timer','volume','louder','softer','mute','unmute','play','pause','next','back','shot','switch_on','switch_off','connect','disconnect','left','right','tile','big','small','front','play_it','change_note','close','web','brighter','dimmer','brightness','shutdown','restart','sleep','empty_bin','dark','light','desktop','lock','report','party','remind','note','notes','note_done','hello','howareyou','thanks','bye','night','who','can','joke','time','date','love','insult','sad','bored','weather','plan']
INTENTS=FILES+REST+['other']
WEIGHT={**{k:3.0 for k in FILES},**{k:1.0 for k in REST},'remind':4.0,'note':3.0,'plan':3.0,'report':1.5,'tidy':1.5,'timer':1.5,'close':2.0,'web':2.5,'play_it':3.0,'change_note':2.0,'tile':1.5,'note_done':1.5,'other':11.0}
_w=[WEIGHT[k] for k in INTENTS]
PRE_EN=["hey momo ","momo ","momo, ","hey ","please ","can you ","could you ","can you please ","would you ","ok ","ok momo ","i want you to ","go ahead and ","now ","just ","hi momo, can you ","quickly "]
PRE_FR=["momo ","momo, ","hey momo ","dis momo, ","s'il te plaît ","stp ","allez ","ok ","maintenant ","bon ","hé "]
POST_EN=[" please"," for me"," now"," thanks"," momo"," ok"," please momo"," real quick"," when you can"," buddy"]
POST_FR=[" stp"," s'il te plaît"," merci"," momo"," maintenant"," pour moi"," vite"," svp"," s'il te plait"]
ORDER=set(FILES+['switch_on','switch_off','connect','disconnect','left','right','tile','big','small','front','play_it','change_note','close','web','brighter','dimmer','brightness','shutdown','restart','sleep','empty_bin','dark','light','tidy','timer','volume','play','shot','lock','remind','note','desktop','notes','pause','mute','louder','softer','next'])
def fold(c):
    import unicodedata
    return ''.join(x for x in unicodedata.normalize('NFD',c) if not unicodedata.combining(x))
def typo(w):
    if len(w)<4 or not w.isalpha(): return w
    i=R.randrange(1,len(w)-1); r=R.random()
    if r<.3: return w[:i]+w[i+1:]
    if r<.6: return w[:i]+w[i+1]+w[i]+w[i+2:]
    if r<.8: return w[:i]+w[i]+w[i:]
    return w[:i]+R.choice("abcdefghijklmnopqrstuvwxyz")+w[i+1:]
def extra(fr):
    """no order at all: "don't...", yes and no, sums, things he can't do"""
    a=R.choice(APPS); n=lambda:R.randint(2,99); w=who(fr)
    if fr: return R.choice([f"(ne|n'|surtout ne|non ne) (verrouille|coupe|mets|lance|arrête|range|éteins|fais) (pas|jamais|rien) (|le pc|le son|la musique|mon bureau|de capture|{a})","(verrouille|coupe|range|supprime|lance) (pas|surtout pas) (|le pc|le son|ça|la musique|mes fichiers)",
        "(oui|non|ok|d'accord|ouais|nan|mdr|lol|ah|hein|quoi|bof|peut-être|ça marche|vas-y|pourquoi|comment ça|je sais pas|rien|laisse tomber)",f"{n()}(%| %| pour cent) de {n()*10}",f"{n()} (+|-|x|*|/|plus|moins|fois) {n()}",f"(désinstalle|installe|mets à jour|télécharge) {a}",
        "(pourquoi|quand|comment) (éteindre|redémarrer) (un pc|un ordinateur|la box)","(le pc|l'ordi|windows) (s'est éteint|a redémarré|s'est mis en veille) (tout seul|hier|cette nuit)","(ferme|ouvre) (la porte|la bouche|les yeux|le robinet)","(ne|surtout ne|n') (ferme|éteins|redémarre|vide) (pas|jamais) (|le pc|la corbeille|chrome|spotify)",f"(envoie|écris|réponds) (un message|un mail|un sms) à {w}",f"(tu m'aimes|tu es content|tu dors|tu as faim|t'as faim|tu manges quoi|t'es marié|tu as des amis|t'es un garçon ou une fille) (?|)",f"(trouve|réserve)-moi (une copine|un travail|un appart|la solution)"])
    return R.choice([f"(don't|do not|never|please don't|no don't) (lock|mute|pause|play|skip|tidy|turn off|shut down|take|start|stop) (|it|the pc|my pc|the music|the sound|my desktop|the timer|a screenshot|{a})",
        "(yes|no|ok|okay|yeah|nope|nah|yep|sure|lol|haha|hmm|what|why|huh|maybe|whatever|nothing|never mind|nvm|idk|i don't know|go on|really|wow|omg|bruh)",f"(|what's |what is |how much is ){n()}(%| %| percent) of {n()*10}",f"(|what's |what is |how much is ){n()} (+|-|x|*|/|plus|minus|times) {n()}",f"(uninstall|install|update|download) {a}",
        "(why did|when did|how did) (the pc|my pc|windows|my laptop) (restart|shut down|turn off|go to sleep)","(the pc|my pc|windows|it) (restarted|shut down|turned off|went to sleep) (by itself|last night|yesterday|again)","(close|open) (the door|your mouth|your eyes|the tap)","(don't|do not|never|please don't) (close|quit|shut down|restart|empty|reboot) (|the pc|the bin|chrome|spotify|anything|it)",f"(send|write|text) (a message|an email|a text) to {w}",f"(text|email|message) {w}",f"(do you love me|are you happy with me|do you sleep|are you hungry|what do you eat|are you married|do you have friends|are you a boy or a girl)","(find|get) me (a girlfriend|a job|a flat|the answer)"])
def ask(fr):
    """questions: he answers those himself, or says he doesn't know"""
    a,b=R.choice([("Paris","Londres"),("Tokyo","New York"),("Rome","Madrid"),("Dubai","Dakar"),("Berlin","Sydney"),("Italie","Espagne"),("Brésil","Japon")]); m=R.randint(1,900); n=noun(fr); w=who(fr)
    if fr:
        u,v=R.sample(["km","miles","kilos","livres","grammes","litres","mètres","pieds","cm","pouces","celsius","fahrenheit","euros","dollars","heures","minutes"],2); e=R.choice(["noël","mon anniversaire","les vacances","l'été","vendredi","le nouvel an","le 14 juillet","halloween"])
        return R.choice([f"(c'est quoi|quelle est) la capitale (de |du |de la ){R.choice([a,b])}",f"(quelle heure il est|il est quelle heure|quelle heure est-il) à {a}",f"(combien de|il reste combien de) (jours|semaines|temps|dodos) (avant|jusqu'à) {e}",f"dans combien de (temps|jours) c'est {e}",f"quel jour (on sera|tombe|ce sera) {e}",
            f"(convertis|converti) {m} {u} en {v}",f"{m} {u} en {v}",f"combien de {u} dans (un|une) {v}",f"combien (font|fait) {m} {u} en {v}",f"(qui|quand|où) (a inventé|a écrit|a construit|a gagné) {R.choice(['le','la'])} {n}",f"(qui est|c'est qui|quel âge a) (le président|la reine|{w}|napoléon|einstein|ce chanteur)",f"pourquoi (le ciel est bleu|la mer est salée|les chats ronronnent|on rêve|{n})",
            f"(c'est quoi|qu'est-ce que) (un|une|le|la) {n}",f"(c'est quoi|quel est) (mon|le) (code|mot de passe|numéro|prénom|nom) (wifi|du portail|de la porte|{n}|)",f"(où|où est-ce que) (sont mes clés|j'ai garé la voiture|est garée la voiture|j'ai mis mes lunettes)",f"(c'est quand|quand est) (l'anniversaire de {w}|noël|mon rendez-vous|mon train)",f"(pile ou face|lance un dé|choisis un nombre entre 1 et {m}|tire au sort)",f"(choisis|tu choisis|plutôt) {n} ou {noun(fr)}",
            f"(comment on dit|comment dit-on) {n} en (anglais|espagnol|italien)",f"(comment on écrit|ça s'écrit comment) {n}",f"traduis {n} en (anglais|espagnol)",f"combien (mesure|pèse|coûte) (la tour eiffel|un éléphant|{n})",f"(comment je m'appelle|tu connais mon prénom|je m'appelle {R.choice(PEOPLE)}|moi c'est {R.choice(PEOPLE)})",f"(comment|comment on fait pour|comment je fais pour) (faire des crêpes|cuire un œuf|perdre du poids|nouer une cravate|{n})","(c'est quoi cette chanson|qui chante ça|c'est qui qui chante|j'ai faim|j'ai soif|j'arrive pas à dormir|raconte-moi un truc intéressant)"])
    u,v=R.sample(["km","miles","kilos","pounds","grams","ounces","liters","meters","feet","cm","inches","celsius","fahrenheit","euros","dollars","hours","minutes","cups"],2); e=R.choice(["christmas","my birthday","the holidays","summer","friday","new year","march 3","halloween","easter"])
    a={"Londres":"London","Italie":"Italy","Brésil":"Brazil"}.get(a,a)
    return R.choice([f"(what's|what is|tell me) the capital of {a}",f"what time is it in {a}",f"(what's|what is) the time in {a}",f"how (many days|many weeks|long|much time) (until|till|before|to|is it until) {e}",f"(what|which) day (is|will it be on|is it on|does it fall on) {e}",
        f"convert {m} {u} (to|into) {v}",f"{m} {u} (in|to) {v}",f"how many {u} (in|are in) (a|one|{m}) {v}",f"how much is {m} {u} in {v}",f"who (invented|wrote|built|won|painted|discovered) the {n}",f"who (is|was) (the president|the king of {a}|{w}|napoleon|einstein|this singer)",f"why (is the sky blue|is the sea salty|do cats purr|do we dream|{n})",f"(what is|what's|what are) (a|an|the|) {n}",
        f"(what's|what is) (my|the) ({n} |)(wifi |door |gate |)(code|password|number|name|size)",f"where (did i park|is the car|are my keys|did i put my glasses|is my {R.choice(['wallet','phone','passport'])})",f"when('s| is) ({w}'s birthday|my flight|my appointment|the {n})",f"(flip a coin|heads or tails|roll a dice|roll the dice|pick a number between 1 and {m}|give me a random number)",f"(choose|pick|decide)(| one| between)(:|) {n} (or|and) {noun(fr)}",f"(should i|shall i) (take|eat|choose|buy) (the |){n} or (the |){noun(fr)}",
        f"how do you (say|spell|write) {n}(| in spanish| in french| in italian)",f"translate {n} (to|into) (french|spanish|german)",f"how (tall|old|big|far|heavy|expensive) is (the eiffel tower|mount everest|the moon|an elephant|{a}|{n})",f"how (do|can) (i|you) (make pancakes|boil an egg|tie a tie|lose weight|learn {n}|fix my {n})",f"how long does it take to {R.choice(['boil an egg','fly to '+a,'learn guitar'])}",f"(what's my name|do you know my name|my name is {R.choice(PEOPLE)}|i'm {R.choice(PEOPLE)}|call me {R.choice(PEOPLE)})","(what song is this|who sings this|what is this song|i'm hungry|i'm thirsty|i can't sleep|tell me something interesting|tell me a fun fact)"])
def bare(fr):
    """something about you, said as it is: to be kept"""
    d=str(R.randint(100,99999)); d=d if R.random()<.7 else pseudo()+d; w=who(fr); m=R.randint(1,28)
    if fr: return R.choice([f"mon (code|mot de passe) (wifi|de carte|de la porte|du portail|de l'alarme|) est {d}",f"le (code|mot de passe) (du wifi|de la porte|du portail|du garage|de l'immeuble|wifi) (est|c'est) {d}",f"l'anniversaire de {w} (est|c'est) le {m} {R.choice(MFR)}",f"mon anniversaire (est|c'est) le {m} {R.choice(MFR)}",f"mon numéro (de client|de téléphone|d'adhérent|de siège|) est (le |){d}",f"ma (pointure|taille) est (du |le |){m+20}",f"ma couleur préférée est le {R.choice(['bleu','vert','rouge'])}",f"(je suis garé|la voiture est garée) (au niveau {m}|rue {R.choice(PEOPLE)}|place {d})",f"mes clés sont (dans le tiroir|chez {w}|sur la table)",f"ma plaque est {d}"])
    return R.choice([f"my (wifi |door |alarm |gate |locker |)(code|password|pin) is {d}",f"the (wifi|door|alarm|gate|garage|building) (code|password) is {d}",f"{w}'s birthday is ({R.choice(MEN)} {m}|on {R.choice(MEN)} {m}|the {m}th of {R.choice(MEN)})",f"my birthday is ({R.choice(MEN)} {m}|on {R.choice(MEN)} {m})",f"my (phone |customer |member |seat |locker |)number is {d}",f"my (shoe |shirt |ring |)size is {m+20}",f"my favorite (color|food|song) is {noun(fr)}",f"(i parked|the car is parked|my car is) (on level {m}|on {R.choice(PEOPLE)} street|in spot {d})",f"my keys are (in the drawer|at {w}'s place|on the table)",f"my (license |)plate is {d}"])
def often(fr):
    t=task(fr)
    if fr: d=R.choice(["tous les jours","chaque jour","tous les matins","tous les soirs","tous les lundis","chaque vendredi","toutes les semaines","chaque mois"]); return R.choice([f"rappelle-moi <W:{d}{R.choice([' '+clock(fr),''])}> (de|d') <X:{t}>",f"<W:{d} {clock(fr)}> rappelle-moi (de|d') <X:{t}>",f"rappelle-moi (de|d') <X:{t}> <W:{d} {clock(fr)}>"])
    d=R.choice(["every day","each day","every morning","every evening","every monday","every friday","every week","every month","every weekday"]); return R.choice([f"remind me <W:{d}{R.choice([' '+clock(fr),''])}> to <X:{t}>",f"<W:{d} {clock(fr)}> remind me to <X:{t}>",f"remind me to <X:{t}> <W:{d} {clock(fr)}>"])
SHORT=[("i'm","im"),("don't","dont"),("what's","whats"),("can't","cant"),("i've","ive"),("where's","wheres"),("it's","its"),("you're","ur"),("you","u"),("are","r"),("please","pls"),("please","plz"),("thanks","thx"),("tomorrow","tmrw"),("right now","rn"),("because","cuz"),("your","ur"),
    ("tu as","t'as"),("tu es","t'es"),("je suis","chuis"),("je suis","jsuis"),("j'ai","jai"),("c'est","cest"),("s'il te plaît","stp"),("quoi","koi"),("qu'est-ce que","keske"),("pas","pa"),("beaucoup","bcp"),("aujourd'hui","ajd"),("rappelle-moi","rappel moi"),("mets","met"),("bonjour","bjr"),("salut","slt")]
def texting(s):
    for a,b in SHORT:
        if R.random()<.6: s=re.sub(r"(?<![\w'])"+re.escape(a)+r"(?![\w'])",b,s)
    return s
def make():
    """(sentence, intent, [(tag, start, end)])"""
    k=R.choices(INTENTS,_w)[0]; fr=R.random()<.48
    s=files(k,fr) if k in FILES else other(fr) if k=='other' else R.choice(simple(fr)[k])
    if k=='open' and R.random()<.15: # a folder of yours, by its name
        s=(R.choice(["ouvre ","ouvre moi ","ouvre-moi ","va dans "])+I(R.choice(["mes ","les ","le dossier ","mon ",""])+R.choice(PFR))) if fr else (R.choice(["open ","show me ","go to ","open up "])+I(R.choice(["my ","the ","","my "])+R.choice(PEN)+R.choice(["",""," folder"])))
        s=s.replace("mon téléch","mes téléch").replace("mes bureau","mon bureau").replace("les bureau","le bureau")
    if k in ('move','copy') and R.random()<.12: # into what was just made: "put my photos in it"
        i=item(fr)
        s=R.choice([f"(mets|range|place|glisse|ajoute)(-moi|) {i} (dans <T:ce dossier>|<T:dedans>|<T:là-dedans>|à l'<T:intérieur>)",f"(déplace|envoie) {i} (dans <T:ce dossier>|<T:dedans>|<T:là-dedans>)"] if fr else
            [f"(put|move|place|drop|add|throw) {i} (in|into|inside) (<T:it>|<T:that folder>|<T:this folder>|<T:there>)",f"(put|move|send) {i} <T:there>"])
        if k=='copy': s=re.sub(r'^\([^)]*\)','(copie|duplique)' if fr else '(copy|duplicate)',s)
    if k=='other' and R.random()<.16: s=extra(fr)
    elif k=='other' and R.random()<.30: s=ask(fr)
    if k=='note' and R.random()<.35: s='<X:'+bare(fr)+'>'
    if k=='remind' and R.random()<.12: s=often(fr)
    # what stands in a slot is not a pattern of its own
    s=pick(s)
    if k in ORDER and not (fr and re.match(r"(tu |peux|pourr|est-ce|je |j'|il |où|c'est)",s)) and not re.match(r"(i |i'|where|do i|what|it'|<|my |the )",s):
        if R.random()<.22: s=R.choice(PRE_FR if fr else PRE_EN)+s
    elif R.random()<.08: s=R.choice(["momo ","hey momo ","momo, "])+s
    if k in ORDER and R.random()<.14: s+=R.choice(POST_FR if fr else POST_EN)
    elif k=='other' and R.random()<.05: s+=" momo"
    if R.random()<.12: s+=R.choice(['?','.','!',' ?',' !','...'])
    if R.random()<.18: s=texting(s)
    if R.random()<.14: # a slip of the finger, outside what must be found
        v=re.split(r'(<.:[^>]*>|\s+)',s); ok=[i for i,w in enumerate(v) if len(w)>3 and w.isalpha()]
        if ok: i=R.choice(ok); v[i]=typo(v[i]); s=''.join(v)
    # pull the marks out
    out,spans,i=[],[],0; n=0; op=None
    while i<len(s):
        if s[i]=='<' and i+2<len(s) and s[i+2]==':': op=(s[i+1],n); i+=3; continue
        if s[i]=='>' and op: spans.append((op[0],op[1],n)); op=None; i+=1; continue
        out.append(s[i]); n+=1; i+=1
    s=''.join(out)
    # the ways people type
    r=R.random()
    if r<.45: s=s.lower()
    elif r<.60: s=cap(s)
    if R.random()<.30:
        f=[fold(c) for c in s]
        if all(len(c)==1 for c in f): s=''.join(f)
    if R.random()<.08: s=s.upper() if R.random()<.15 and len(s.upper())==len(s) else s
    if R.random()<.25: s=s.replace("'",R.choice(["’","'"," "]))
    return s,k,spans
if __name__=='__main__':
    R.seed(1)
    for _ in range(60): print(make())
