# Runs your program for Desktop Hub: says when it waits for you, what went wrong and where, and
# what was in every box at each line (the first few hundred of them).
import builtins, itertools, json, reprlib, sys, types

MOST = 300
NAME = "<your program>"
stops = []


def tell(**what):
    sys.stdout.flush()
    sys.stderr.write("\x02" + json.dumps(what) + "\n")
    sys.stderr.flush()


class Short(reprlib.Repr):
    def __init__(self):
        super().__init__()
        self.maxlist = self.maxtuple = self.maxset = self.maxdict = self.maxdeque = 10
        self.maxstring, self.maxlevel = 60, 3

    # (in the order they are in, and only the first ones: sorting a big one at every line is slow,
    # and would compare your own things)
    def repr_dict(self, x, level):
        if not x or level <= 0:
            return "{...}" if x else "{}"
        some = [f"{self.repr1(k, level - 1)}: {self.repr1(v, level - 1)}" for k, v in itertools.islice(x.items(), self.maxdict)]
        return "{" + ", ".join(some + ["..."] * (len(x) > self.maxdict)) + "}"

    def repr_set(self, x, level):
        if not x or level <= 0:
            return "{...}" if x else "set()"
        some = list(itertools.islice(x, self.maxset))
        if len({type(v) for v in some}) == 1 and type(some[0]) in (int, float, str):
            some.sort()
        return "{" + ", ".join([self.repr1(v, level - 1) for v in some] + ["..."] * (len(x) > self.maxset)) + "}"

    repr_frozenset = repr_set

    # (never the __repr__ of your own things: that would run your program)
    def repr_instance(self, x, level):
        if type(x) in (float, bool, type(None), range, complex):
            return repr(x)
        return "a " + type(x).__name__


short = Short()


def value(x):
    try:
        if type(x) is int and x.bit_length() > 200:
            return "a very big number"
        mine = getattr(type(x), "__module__", "") == "__main__" and vars(x)
        if mine:
            text = ", ".join(f"{k} = {short.repr(v)}" for k, v in list(mine.items())[:5])
            text = f"{type(x).__name__}: {text}"
        else:
            text = short.repr(x)
    except Exception:
        text = "?"
    return text if len(text) <= 80 else text[:78] + ".."


def boxes(names):
    skip = (types.ModuleType, types.FunctionType, types.BuiltinFunctionType, type)
    out = []
    for k, v in list(names.items()):
        if not k.startswith(("_", ".")) and not isinstance(v, skip):
            out.append([k[:24], value(v)])
    return out[-12:]


def send():
    sys.settrace(None)
    for s in stops:
        tell(stop=s)
    stops.clear()


def note(frame, line):
    f = frame.f_code.co_name
    stops.append([line, "" if f.startswith("<") else f[:40], boxes(frame.f_locals)])


def trace(frame, event, arg):
    if frame.f_code.co_filename != NAME:
        return None
    if event == "line":
        note(frame, frame.f_lineno)
        if len(stops) >= MOST:
            send()
            return None
    return trace


def main():
    with open(sys.argv[1], encoding="utf-8") as f:
        source = f.read()
    check = sys.argv[2] == "check"

    def ask(prompt="", /):
        if not check:
            sys.stdout.write(str(prompt))
            tell(asks=True)
        line = sys.stdin.readline()
        if not line:
            raise EOFError("nothing more was typed")
        return line.rstrip("\r\n")

    builtins.input = ask
    try:
        code = compile(source, NAME, "exec")
    except SyntaxError as e:
        return tell(kind=type(e).__name__, msg=str(e.msg), line=e.lineno)
    except ValueError as e:
        return tell(kind="ValueError", msg=str(e), line=None)
    names = {"__name__": "__main__"}
    if not check:
        sys.settrace(trace)
    try:
        exec(code, names)
    except SystemExit:
        send()
    except BaseException as e:
        send()
        line, tb = None, e.__traceback__
        while tb:
            if tb.tb_frame.f_code.co_filename == NAME:
                line = tb.tb_lineno
            tb = tb.tb_next
        return tell(kind=type(e).__name__, msg=str(e)[:400], line=line)
    else:
        sys.settrace(None)
        if stops:
            # (what is in the boxes at the very end)
            stops.append([0, "", boxes(names)])
        send()
    tell(done=True)


main()
