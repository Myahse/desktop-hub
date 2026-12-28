# Runs your program for Desktop Hub: says when it waits for you, and what went wrong and where.
import builtins, json, sys


def tell(**what):
    sys.stdout.flush()
    sys.stderr.write("\x02" + json.dumps(what) + "\n")
    sys.stderr.flush()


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
        code = compile(source, "<your program>", "exec")
    except SyntaxError as e:
        return tell(kind=type(e).__name__, msg=str(e.msg), line=e.lineno)
    except ValueError as e:
        return tell(kind="ValueError", msg=str(e), line=None)
    try:
        exec(code, {"__name__": "__main__"})
    except SystemExit:
        pass
    except BaseException as e:
        line, tb = None, e.__traceback__
        while tb:
            if tb.tb_frame.f_code.co_filename == "<your program>":
                line = tb.tb_lineno
            tb = tb.tb_next
        return tell(kind=type(e).__name__, msg=str(e)[:400], line=line)
    tell(done=True)


main()
