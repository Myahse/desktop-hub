// Momo's own sense of a level: where he can stand, how high and how far he jumps, which walls he can climb
// or shoot through, and from that the way to any place. The search runs beside the game, never in it.
using System;
using System.Collections.Generic;
using System.IO;
using UnityEngine;

namespace Momo
{
    /// One step of a way: what to do to get from one place to the next.
    public struct Leg
    {
        public int c, r, kind;       // where it ends: 0 standing, 1 on the wall to his left, 2 to his right, 3 on a ladder
        public int fc, fr, fkind;    // where it starts
        public char how;             // w walk, j jump, s jump at a sprint, f fall, d dig, c climb, o over the edge, b back to the wall under an edge, l ladder
        public int dir, stop;        // which side; how far a jump is steered
        public bool high;            // the jump button held
        public float cost;
    }

    /// What he remembers of one level: where he died, and which step didn't work.
    public class Memory
    {
        readonly Dictionary<string, float> bad = new Dictionary<string, float>();
        public string level = "";
        static string File1 { get { return Path.Combine(Seat.Dir, "learned.txt"); } }

        public void Open(string name)
        {
            if (level == name) return;
            level = name;
            bad.Clear();
            try
            {
                foreach (var l in File.ReadAllLines(File1))
                {
                    var v = l.Split('\t');
                    if (v.Length == 3 && v[0] == name) { float was; bad.TryGetValue(v[1], out was); bad[v[1]] = was + float.Parse(v[2], System.Globalization.CultureInfo.InvariantCulture); }
                }
            }
            catch (Exception) { }
        }

        void Add(string what, float much)
        {
            float was;
            bad.TryGetValue(what, out was);
            if (was > 60) return;
            bad[what] = was + much;
            try { File.AppendAllText(File1, level + "\t" + what + "\t" + much.ToString(System.Globalization.CultureInfo.InvariantCulture) + "\r\n"); } catch (Exception) { }
        }

        public static string Name(Leg e) { return "" + e.how + e.dir + " " + e.fc + "," + e.fr + "," + e.fkind + (e.how == 'j' || e.how == 's' ? " " + e.stop + (e.high ? "h" : "") : ""); }
        public void Failed(Leg e) { Add(Name(e), 12); }
        public void Died(int c, int r) { Add("x " + c + "," + r, 5); }

        public Dictionary<string, float> Copy() { return new Dictionary<string, float>(bad); }
        public bool Deadly(int c, int r)
        {
            for (int i = -3; i <= 3; i++) for (int j = -2; j <= 2; j++) if (bad.ContainsKey("x " + (c + i) + "," + (r + j))) return true;
            return false;
        }
    }

    /// A copy of the level around him, and the search in it.
    public class Routes
    {
        const int Wide = 110;
        public int c0, w, h;
        bool[] solid, hard, plat, ladder;
        float speed, force, hold;
        Dictionary<string, float> bad;
        float[] sore; // near a place where he died
        Leg[] came; float[] cost; bool[] done;
        int from;
        public volatile bool ready;
        public string trouble;

        int At(int c, int r) { return (c - c0) * h + r; }
        bool In(int c, int r) { return c >= c0 && c < c0 + w && r >= 0 && r < h; }
        bool Solid(int c, int r) { return c < c0 || c >= c0 + w || r >= 0 && r < h && solid[At(c, r)]; }
        bool Free(int c, int r) { return !Solid(c, r) && !Solid(c, r + 1); }
        bool Stand(int c, int r) { return In(c, r) && Free(c, r) && (Solid(c, r - 1) && r > 0 || plat[At(c, r)] || Ladder(c, r - 1) && !Ladder(c, r)); }
        bool Ladder(int c, int r) { return In(c, r) && ladder[At(c, r)]; }

        /// Takes the copy (on the game's own thread) and starts the search.
        public Routes(TestVanDammeAnim b, Memory m)
        {
            int c = Map.GetCollumn(b.X), width = Map.GetMaxCollumns();
            c0 = Mathf.Max(0, c - 40);
            w = Mathf.Min(width, c0 + Wide) - c0;
            h = Map.GetMaxRows() + 4;
            solid = new bool[w * h]; hard = new bool[w * h]; plat = new bool[w * h]; ladder = new bool[w * h];
            int top = Map.GetMaxRows();
            int mask = Map.groundLayer | Map.platformLayer;
            for (int i = c0; i < c0 + w; i++)
                for (int r = 0; r < top; r++)
                {
                    int a = At(i, r);
                    solid[a] = Map.IsBlockSolid(i, r);
                    if (solid[a]) hard[a] = Map.IsBlockInvulnerable(i, r);
                    else
                    {
                        ladder[a] = Map.IsBlockLadder(i, r);
                        if (r > 0 && !(solid[a - 1])) { RaycastHit hit; plat[a] = Physics.Raycast(new Vector3(i * 16f, r * 16f + 7.5f, 0), Vector3.down, out hit, 15.4f, mask); }
                    }
                }
            // (a billboard or a crate: its top is a floor, its inside is not)
            speed = b.speed / 16f; force = b.jumpForce / 16f; hold = b.JUMP_TIME;
            bad = m.Copy();
            sore = new float[w * h];
            foreach (var e in bad)
            {
                if (e.Key[0] != 'x') continue;
                var v = e.Key.Substring(2).Split(',');
                int dc = int.Parse(v[0]), dr = int.Parse(v[1]);
                for (int i = -2; i <= 2; i++) for (int j = -1; j <= 1; j++) if (In(dc + i, dr + j)) sore[At(dc + i, dr + j)] += Mathf.Min(4f, e.Value * 0.3f);
            }
            int row = Map.GetRow(b.Y + 4f);
            for (int down = 0; down < h && !Stand(c, row) && !Ladder(c, row) && row > 0; down++) row--;
            from = In(c, row) ? At(c, row) * 4 + (Stand(c, row) || !Ladder(c, row) ? 0 : 3) : -1;
            System.Threading.ThreadPool.QueueUserWorkItem(delegate
            {
                try { if (from >= 0) Search(); } catch (Exception e) { trouble = e.ToString(); }
                ready = true;
            });
        }

#if DEV
        /// The same from a level written down, to try the search without the game.
        public Routes(string[] rows, int c, int r)
        {
            h = rows.Length + 4; w = 0;
            foreach (var l in rows) w = Mathf.Max(w, l.Length);
            solid = new bool[w * h]; hard = new bool[w * h]; plat = new bool[w * h]; ladder = new bool[w * h]; sore = new float[w * h];
            for (int i = 0; i < rows.Length; i++) for (int k = 0; k < rows[i].Length; k++)
            { int a = At(k, rows.Length - 1 - i); char q = rows[i][k]; solid[a] = q == '#' || q == '@'; hard[a] = q == '@'; ladder[a] = q == 'H'; plat[a] = q == '-'; }
            speed = 110 / 16f; force = 260 / 16f; hold = 0.123f; bad = new Dictionary<string, float>();
            while (r > 0 && !Stand(c, r) && !Ladder(c, r)) r--;
            from = At(c, r) * 4 + (Stand(c, r) ? 0 : 3);
            Search(); ready = true;
        }
#endif
        // the cheapest way to every place, nearest first
        readonly List<int> heap = new List<int>();
        readonly List<float> heat = new List<float>();
        void Push(int n, float v)
        {
            int i = heap.Count; heap.Add(n); heat.Add(v);
            while (i > 0) { int p = (i - 1) / 2; if (heat[p] <= v) break; heap[i] = heap[p]; heat[i] = heat[p]; i = p; }
            heap[i] = n; heat[i] = v;
        }
        int Pop()
        {
            int best = heap[0], last = heap.Count - 1, n = heap[last]; float v = heat[last];
            heap.RemoveAt(last); heat.RemoveAt(last);
            if (last > 0)
            {
                int i = 0;
                while (true) { int k = 2 * i + 1; if (k >= last) break; if (k + 1 < last && heat[k + 1] < heat[k]) k++; if (heat[k] >= v) break; heap[i] = heap[k]; heat[i] = heat[k]; i = k; }
                heap[i] = n; heat[i] = v;
            }
            return best;
        }

        void Search()
        {
            int n = w * h * 4;
            came = new Leg[n]; cost = new float[n]; done = new bool[n];
            for (int i = 0; i < n; i++) cost[i] = 1e9f;
            cost[from] = 0; Push(from, 0);
            int looked = 0;
            while (heap.Count > 0 && looked < 14000)
            {
                int a = Pop();
                if (done[a]) continue;
                done[a] = true; looked++;
                int kind = a & 3, c = (a >> 2) / h + c0, r = (a >> 2) % h;
                if (kind == 0) Standing(a, c, r);
                else if (kind == 3) OnLadder(a, c, r);
                else OnWall(a, c, r, kind);
            }
        }

        void To(int a, int c, int r, int kind, char how, int dir, float much, int stop, bool high)
        {
            if (!In(c, r)) return;
            int b = At(c, r) * 4 + kind;
            if (done[b]) return;
            var e = new Leg { fc = (a >> 2) / h + c0, fr = (a >> 2) % h, fkind = a & 3, c = c, r = r, kind = kind, how = how, dir = dir, stop = stop, high = high };
            float worse;
            if (bad.TryGetValue(Memory.Name(e), out worse)) much += worse;
            e.cost = much + sore[b >> 2];
            float all = cost[a] + e.cost;
            if (all < cost[b]) { cost[b] = all; came[b] = e; Push(b, all); }
        }

        void Standing(int a, int c, int r)
        {
            for (int d = -1; d <= 1; d += 2)
            {
                if (Free(c + d, r))
                {
                    if (Stand(c + d, r)) To(a, c + d, r, 0, 'w', d, 1, 0, false);
                    else
                    {
                        Fly(a, c + d * 0.6f, r, 0, 0, d, 1, false, 'f');
                        // (over the edge, and back to hold on to the wall below it)
                        if (r > 1 && Solid(c, r - 1) && !Solid(c + d, r - 1)) To(a, c + d, r - 1, d < 0 ? 2 : 1, 'b', d, 2.5f, 0, false);
                    }
                }
                else if (Solid(c + d, r))
                {
                    if (!Solid(c, r + 1) && !Solid(c, r + 2)) To(a, c, r + 1, d < 0 ? 1 : 2, 'c', d, 1.6f, 0, false);
                }
                if (Dig(c + d, r) || Dig(c + d, r + 1))
                {
                    bool can = In(c + d, r) && !hard[At(c + d, r)] && In(c + d, r + 1) && !hard[At(c + d, r + 1)];
                    if (can && Solid(c + d, r - 1)) To(a, c + d, r, 0, 'd', d, (Dig(c + d, r) ? 5 : 0) + (Dig(c + d, r + 1) ? 6 : 0) + 1, 0, false);
                }
                // (over a wide hole: two steps back, and at a sprint)
                if (Free(c + d, r) && !Stand(c + d, r) && Stand(c - d, r) && Stand(c - 2 * d, r)) for (int n = 5; n <= 9; n++) Fly(a, c + d * 0.3f, r, 1, 1, d, n, true, 's');
                if (!Ladder(c, r) && !Ladder(c, r + 1)) for (int n = 1; n <= 6; n++) { Fly(a, c, r, 1, 1, d, n, true, 'j'); if (n <= 3) Fly(a, c, r, 1, 0, d, n, false, 'j'); }
            }
            if (Ladder(c, r)) To(a, c, r, 3, 'l', 0, 0.3f, 0, false);
            else if (Ladder(c, r + 1)) To(a, c, r + 1, 3, 'l', 1, 1, 0, false);
            if (Ladder(c, r - 1)) To(a, c, r - 1, 3, 'l', -1, 1, 0, false);
        }

        bool Dig(int c, int r) { return In(c, r) && solid[At(c, r)] && !hard[At(c, r)]; }

        void OnWall(int a, int c, int r, int kind)
        {
            int d = kind == 1 ? -1 : 1;
            if (Solid(c + d, r))
            {
                if (!Solid(c, r + 1) && !Solid(c, r + 2) && r < h - 3) To(a, c, r + 1, kind, 'c', d, 0.9f, 0, false);
            }
            else if (Stand(c + d, r)) To(a, c + d, r, 0, 'o', d, 1, 0, false);
            else if (Free(c + d, r)) Fly(a, c + d * 0.6f, r, 0, 0, d, 1, false, 'o');
            // (off a wall the game gives half a jump: holding the button adds nothing)
            for (int n = 1; n <= 5; n += 1) Fly(a, c, r, 1, 0, -d, n, true, 'j');
            Fly(a, c, r, 0, 0, 0, 0, false, 'f');
        }

        void OnLadder(int a, int c, int r)
        {
            if (Ladder(c, r + 1)) To(a, c, r + 1, 3, 'l', 1, 1, 0, false);
            else if (Stand(c, r + 1)) To(a, c, r + 1, 0, 'l', 1, 1, 0, false);
            if (Ladder(c, r - 1)) To(a, c, r - 1, 3, 'l', -1, 1, 0, false);
            if (Stand(c, r)) To(a, c, r, 0, 'l', 0, 0.3f, 0, false);
            for (int d = -1; d <= 1; d += 2) if (Stand(c + d, r)) To(a, c + d, r, 0, 'w', d, 1.2f, 0, false);
        }

        /// A jump or a fall as the game moves him, until he stands somewhere or meets a wall he can hold on to.
        void Fly(int a, float x, float y, int jumps, int held, int dir, int stop, bool high, char how)
        {
            float much1 = how == 'j' ? 1.5f : 0.3f, pace = how == 's' ? speed * 1.33f : speed;
            const float dt = 0.03f, G = 1100f / 16f, Fall = 400f / 16f;
            float vy = jumps == 1 ? force : 0, t = 0, goal = Mathf.Round(x) + (how == 'j' || how == 's' ? dir * stop : 0), press = held == 1 ? hold : 0;
            if (how == 's') much1 = 3f; else if (how != 'j') goal = x + dir * 0.4f;
            int c = Mathf.RoundToInt(x);
            while (t < 3f)
            {
                t += dt;
                if (t > press || vy <= 0) vy = Mathf.Max(-Fall, vy - G * dt);
                float nx = x;
                // (a short one goes up first, then to the side: past the edge of what hangs over him)
                if (dir != 0 && (goal - x) * dir > 0 && !(how == 'j' && stop == 1 && t < 0.17f)) { nx = x + dir * Mathf.Min(pace * dt, Mathf.Abs(goal - x)); }
                float ny = y + vy * dt;
                int nr = Mathf.FloorToInt(y + 0.01f);
                // a wall at his side
                int side = Mathf.RoundToInt(nx + dir * 0.32f);
                if (dir != 0 && side != c && (Solid(side, nr) || Solid(side, nr + 1)))
                {
                    if (vy < force * 0.8f || how != 'j' && how != 's')
                    {
                        if (Solid(side, nr) && In(c, nr) && Free(c, nr)) To(a, c, nr, dir < 0 ? 1 : 2, how, dir, t * 7f + much1, stop, high);
                    }
                    nx = x;
                    // (he slides along it, and may still get over it)
                }
                x = nx; c = Mathf.RoundToInt(x);
                if (vy > 0)
                {
                    if (Solid(c, Mathf.FloorToInt(ny + 1.05f))) { vy = 0; press = 0; ny = y; }
                    y = ny;
                }
                else
                {
                    int was = Mathf.FloorToInt(y + 0.01f), now = Mathf.FloorToInt(ny);
                    for (int r = was; r >= now; r--)
                    {
                        if (r < 1) return; // out of the level
                        if (In(c, r) && Ladder(c, r) && how == 'j' && t > 0.2f) { To(a, c, r, 3, how, dir, t * 7f + 2f, stop, high); }
                        if (r <= y + 0.01f && Stand(c, r) && (ny <= r + 0.01f || plat[At(c, r)] && !Solid(c, r - 1)))
                        {
                            // (one block of room: a landing right on an edge is a risk)
                            float risk = Stand(c + 1, r) || Stand(c - 1, r) || Solid(c + 1, r) || Solid(c - 1, r) ? 0 : 1.5f;
                            if (c != (a >> 2) / h + c0 || r != (a >> 2) % h) To(a, c, r, 0, how, dir, t * 7f + much1 + risk, stop, high);
                            return;
                        }
                    }
                    y = ny;
                }
            }
        }

        /// What it takes to get there (1e9: no way found). "near": how many blocks beside it are good enough.
        public float Price(int c, int r, int near, out int node)
        {
            node = -1; float best = 1e9f;
            if (cost == null) return best;
            for (int i = -near; i <= near; i++) for (int j = -1; j <= near; j++) for (int k = 0; k < 4; k++)
            {
                if (!In(c + i, r + j)) continue;
                int a = At(c + i, r + j) * 4 + k;
                float v = cost[a] + Mathf.Abs(i) + 1.5f * Mathf.Abs(j) + (k == 1 || k == 2 ? 2 : 0);
                if (done[a] && v < best) { best = v; node = a; }
            }
            return best;
        }

        /// No way there: the place he can reach from which it is least far.
        public int Closest(int c, int r)
        {
            int node = -1; float best = 1e9f;
            if (cost == null) return -1;
            for (int a = 0; a < cost.Length; a++)
            {
                if (!done[a] || (a & 3) == 1 || (a & 3) == 2) continue;
                int ac = (a >> 2) / h + c0, ar = (a >> 2) % h;
                float v = cost[a] * 0.25f + 3f * Mathf.Abs(ac - c) + 1.5f * Mathf.Abs(ar - r);
                if (v < best) { best = v; node = a; }
            }
            return node;
        }

        public List<Leg> Way(int node)
        {
            var l = new List<Leg>();
            for (int i = 0; node >= 0 && node != from && i < 400; i++) { var e = came[node]; l.Add(e); node = At(e.fc, e.fr) * 4 + e.fkind; }
            l.Reverse();
            return l;
        }
    }
}
