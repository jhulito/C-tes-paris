"""Fabrique un faux tournoi Space KO au format des historiques Winamax (données de test).

    python3 tests/genere_tournoi.py <dossier> [nombre_de_mains] [graine]
"""
import itertools, os, random, sys, time

R, C = "23456789TJQKA", "cdhs"
dossier, nb = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 60
rnd = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
NIVEAUX = [(100, 200, 25), (150, 300, 40), (200, 400, 50), (300, 600, 75), (400, 800, 100), (600, 1200, 150), (800, 1600, 200), (1000, 2000, 250)]
DUREE, TID, NOM = 360, str(900000000 + rnd.randrange(10**6)), "SPACE KO TEST"


def force5(c):
    r = sorted((R.index(x[0]) for x in c), reverse=True)
    n = sorted(((r.count(x), x) for x in set(r)), reverse=True)
    f, u = len({x[1] for x in c}) == 1, sorted(set(r), reverse=True)
    q = u[0] if len(u) == 5 and u[0] - u[4] == 4 else 3 if u == [12, 3, 2, 1, 0] else None
    forme = [x[0] for x in n]
    cat = 8 if f and q is not None else 7 if forme[0] == 4 else 6 if forme == [3, 2] else 5 if f else 4 if q is not None else 3 if forme[0] == 3 else 2 if forme[:2] == [2, 2] else 1 if forme[0] == 2 else 0
    return (cat, [q] if q is not None and cat in (4, 8) else [x[1] for x in n])


force = lambda c: max(force5(x) for x in itertools.combinations(c, 5))


def qualite(m):
    a, b = sorted((R.index(x[0]) for x in m), reverse=True)
    return (30 + 5 * a if a == b else 0) + 2.2 * a + b + (6 if m[0][1] == m[1][1] else 0) - min(a - b, 5) * 1.5


noms = ["Hero", "Alpha B.", "Bravo", "Chat (noir)", "Delta", "Echo"]
j = [{"nom": n, "s": 20000, "p": 5.0} for n in noms]
t0 = int(time.time()) - 86400 * 2
t, bouton, sortie, hid = t0 + 40, 0, [], 1
z = lambda x: f"{x:g}"
for k in range(nb):
    if j[0]["s"] <= 0:
        break
    for i, x in enumerate(j):
        if x["s"] <= 0:
            j[i] = {"nom": f"Joueur{hid}", "s": rnd.randrange(8000, 45000, 25), "p": rnd.choice([5.0, 5.0, 7.5, 11.25])}
    niv = min((t - t0) // DUREE, len(NIVEAUX) - 1)
    sb, bb, ante = NIVEAUX[niv]
    L = [f'Winamax Poker - Tournament "{NOM}" buyIn: 9€ + 1€ level: {niv+1} - HandId: #{TID}-{hid}-{t} - Holdem no limit ({ante}/{sb}/{bb}) - {time.strftime("%Y/%m/%d %H:%M:%S", time.gmtime(t))} UTC',
         f"Table: '{NOM}({TID})#0012' 6-max (real money) Seat #{bouton+1} is the button"]
    L += [f"Seat {i+1}: {x['nom']} ({x['s']}, {z(x['p'])}€ bounty)" for i, x in enumerate(j)]
    paquet = [r + c for r in R for c in C]
    rnd.shuffle(paquet)
    mains = [[paquet.pop(), paquet.pop()] for _ in j]
    plateau = [paquet.pop() for _ in range(5)]
    mise, total, couche = [0] * 6, [0] * 6, set()
    pose = lambda i, m: (mise.__setitem__(i, mise[i] + m), total.__setitem__(i, total[i] + m), j[i].__setitem__("s", j[i]["s"] - m))
    fin = lambda i: " and is all-in" if j[i]["s"] == 0 else ""
    L.append("*** ANTE/BLINDS ***")
    for i, x in enumerate(j):
        a = min(ante, x["s"]); total[i] += a; x["s"] -= a
        L.append(f"{x['nom']} posts ante {a}{fin(i)}")
    isb, ibb = (bouton + 1) % 6, (bouton + 2) % 6
    for i, m, n in ((isb, sb, "small"), (ibb, bb, "big")):
        m = min(m, j[i]["s"])
        if m: pose(i, m); L.append(f"{j[i]['nom']} posts {n} blind {m}{fin(i)}")
    L.append(f"Dealt to Hero [{' '.join(mains[0])}]")
    for rue in range(4):
        vivants = [i for i in range(6) if i not in couche]
        if len(vivants) < 2: break
        if rue == 0:
            L.append("*** PRE-FLOP ***"); ordre, enjeu, pas = [(bouton + 3 + d) % 6 for d in range(6)], bb, bb
        else:
            n = rue + 2; b = plateau[:n]
            L.append(f"*** {['','FLOP','TURN','RIVER'][rue]} *** [{' '.join(b[:3] if rue == 1 else b[:-1])}]" + (f"[{b[-1]}]" if rue > 1 else ""))
            mise[:] = [0] * 6; ordre, enjeu, pas = [(bouton + 1 + d) % 6 for d in range(6)], 0, bb
        file, relances = [i for i in ordre if i not in couche and j[i]["s"] > 0], 0
        if len(file) < 2 and (rue > 0 or not file): continue
        while file:
            i = file.pop(0); x = j[i]
            if len([v for v in range(6) if v not in couche]) == 1: break
            payer, pot = min(enjeu - mise[i], x["s"]), sum(total)
            if rue == 0:
                q = qualite(mains[i]) + rnd.gauss(0, 4) + 3 * (i == bouton) - 9 * relances - 7 * (payer > 6 * bb)
                q_call, q_rel = 25, 31
            else:
                f = force(mains[i] + plateau[:rue + 2])
                q = f[0] * 14 + (f[1][0] if f[0] == 1 else 0) + rnd.gauss(0, 9) - 10 * payer / max(pot, 1)
                q_call, q_rel = 14, 25
            relancer = q > q_rel and relances < 3 and x["s"] > payer
            if relancer:
                vers = (int(2.1 * bb) if relances == 0 else 3 * enjeu) if rue == 0 else (int(pot * rnd.choice([.33, .5, .75])) if enjeu == 0 else int(2.8 * enjeu))
                vers = max(vers, enjeu + pas)
                if vers - mise[i] > 0.6 * x["s"]: vers = mise[i] + x["s"]
                if vers <= enjeu: relancer = False
            if relancer:
                avant = enjeu; pas = max(pas, vers - enjeu); pose(i, vers - mise[i])
                L.append(f"{x['nom']} bets {vers}{fin(i)}" if avant == 0 else f"{x['nom']} raises {vers-avant} to {vers}{fin(i)}")
                enjeu = vers; relances += 1
                d = ordre.index(i); file = [v for v in ordre[d + 1:] + ordre[:d] if v not in couche and j[v]["s"] > 0]
            elif payer == 0: L.append(f"{x['nom']} checks")
            elif q > q_call: pose(i, payer); L.append(f"{x['nom']} calls {payer}{fin(i)}")
            else: couche.add(i); L.append(f"{x['nom']} folds")
    vivants = [i for i in range(6) if i not in couche]
    # rendre la mise non payée
    tri = sorted(total, reverse=True)
    for i in range(6):
        if total[i] == tri[0] > tri[1]: j[i]["s"] += total[i] - tri[1]; total[i] = tri[1]
    vus = plateau if len(vivants) > 1 else []
    if len(vivants) > 1:
        L.append("*** SHOW DOWN ***")
        L += [f"{j[i]['nom']} shows [{' '.join(mains[i])}] (Main)" for i in vivants]
    base, prec = sorted(set(total[i] for i in vivants)), 0
    for n, lim in enumerate(base):
        pot = sum(min(x, lim) - min(x, prec) for x in total) + (sum(max(0, x - base[-1]) for x in total) if lim == base[-1] else 0)
        el = [i for i in vivants if total[i] >= lim]; prec = lim
        m = max(force(mains[i] + plateau) for i in el) if len(el) > 1 else None
        g = [i for i in el if m is None or force(mains[i] + plateau) == m]
        for i in g:
            j[i]["s"] += pot // len(g); L.append(f"{j[i]['nom']} collected {pot//len(g)} from " + ("pot" if len(base) == 1 else "main pot" if n == 0 else f"side pot {n}"))
        for i in el:
            if i not in g and j[i]["s"] == 0 and total[i] == lim: j[g[0]]["p"] += j[i]["p"] / 2
    L += ["*** SUMMARY ***", f"Total pot {sum(total)} | No rake"] + ([f"Board: [{' '.join(vus)}]"] if vus else [])
    sortie.append("\n".join(L)); hid += 1; t += rnd.randrange(35, 75); bouton = (bouton + 1) % 6
os.makedirs(dossier, exist_ok=True)
base = os.path.join(dossier, f"{time.strftime('%Y%m%d', time.gmtime(t0))}_{NOM}({TID})_real_holdem_no-limit")
open(base + ".txt", "w").write("\n\n\n".join(sortie) + "\n")
niveaux = ",".join(f"{a}-{b}:{c}:{DUREE}:holdem-no-limit" for a, b, c in NIVEAUX)
open(base + "_summary.txt", "w").write(f"""Winamax Poker - Tournament summary : {NOM}({TID})
Player : Hero
Buy-In : 9€ + 1€
Registered players : 1500
Mode : tt
Type : knockout
Speed : semiturbo
Flight ID : 0
Levels : Levels : [{niveaux}]
Prizepool : 13500€
Tournament started {time.strftime("%Y/%m/%d %H:%M:%S", time.gmtime(t0))} UTC
You played {(t-t0)//60}min 5s
You finished in 260th place
You won Bounty 7.50€
""")
print(f"{hid-1} mains dans {base}.txt")
