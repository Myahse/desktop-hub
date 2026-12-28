//! The second half of learning Python: four more chapters, and four projects. A project grows:
//! each step goes on with the program you wrote in the one before.

use super::lessons::{Chapter, Step, NONE};

pub const WORDS: Chapter = Chapter {
    title: "Words up close",
    project: false,
    steps: &[
        Step {
            id: "slice",
            title: "A piece of a word",
            text: "A word is like a list of letters: word[0] is the first one, and word[-1] the last.\n\nWith a colon you take a piece: word[0:3] starts at 0 and stops before 3.",
            shows: r#"word = "bamboo"
print(word[0])
print(word[0:3])"#,
            task: "Show the first letter of animal, then its last letter, then its first four letters. Three lines.",
            start: "animal = \"elephant\"\n",
            must: &["animal["],
            hints: ["Three prints. For the last letter, count from the end: -1.", "The third is print(animal[0:4])."],
            answer: "animal = \"elephant\"\nprint(animal[0])\nprint(animal[-1])\nprint(animal[0:4])\n",
            ..NONE
        },
        Step {
            id: "lower",
            title: "YES, yes and Yes",
            text: "People type as they like: with capitals, with spaces around. lower() makes every letter small, strip() takes the spaces off both ends. You can put them one after the other.\n\nThey give back a new word. The old one stays as it was.",
            shows: r#"reply = "  Hello "
print(reply.strip().lower())"#,
            task: "Ask to go on. If the answer is yes, however it is written, show: Let's go. Otherwise show: Bye",
            start: "reply = input(\"Go on? \")\n",
            must: &["lower(|upper(|casefold(", "if"],
            typed: &["yes", "YES", " Yes ", "no"],
            hints: ["First clean it: reply = reply.strip().lower()", "Then an if with == \"yes\", and an else."],
            answer: "reply = input(\"Go on? \")\nreply = reply.strip().lower()\nif reply == \"yes\":\n    print(\"Let's go\")\nelse:\n    print(\"Bye\")\n",
            ..NONE
        },
        Step {
            id: "join",
            title: "Cut and glue",
            text: "split() cuts a text into a list of words. join() does the opposite: it glues a list together, with whatever you put in front between the parts.",
            shows: r#"parts = "a b c".split()
print(parts)
print("+".join(parts))"#,
            task: "Turn the text into: red-green-blue. Use split and join.",
            start: "colors = \"red green blue\"\n",
            must: &["split(", "join("],
            hints: ["parts = colors.split() gives you the list.", "The glue comes first: \"-\".join(parts)"],
            answer: "colors = \"red green blue\"\nparts = colors.split()\nprint(\"-\".join(parts))\n",
            ..NONE
        },
        Step {
            id: "palindrome",
            title: "Backwards",
            text: "word[::-1] is the word from back to front. Some words stay the same that way: level, kayak, noon.\n\nA question like a == b is itself True or False, and a function can give that back.",
            shows: r#"print("panda"[::-1])
print(3 == 3)"#,
            task: "Make a function called mirror that takes a word and gives back True when it reads the same backwards, otherwise False.",
            start: "def mirror(word):\n    \n",
            must: &["def mirror", "return"],
            tries: "\nprint(mirror(\"kayak\"))\nprint(mirror(\"panda\"))\nprint(mirror(\"noon\"))\n",
            hints: ["Compare word with word[::-1].", "One line is enough: return, then the comparison with ==."],
            answer: "def mirror(word):\n    return word == word[::-1]\n",
            ..NONE
        },
        Step {
            id: "initials",
            title: "Little program: initials",
            text: "Now put it together. Start with an empty word \"\" and glue one letter to it each turn, just as you added up numbers.",
            shows: r#"made = ""
for part in ["sun", "sea"]:
    made = made + part[0]
print(made)"#,
            task: "Make a function called initials that takes a full name and gives back its first letters as capitals: ada lovelace gives AL.",
            start: "def initials(name):\n    made = \"\"\n    \n",
            must: &["def initials", "return", "upper("],
            tries: "\nprint(initials(\"ada lovelace\"))\nprint(initials(\"Momo\"))\nprint(initials(\"john ronald reuel tolkien\"))\n",
            hints: ["Walk through name.split(), and take [0] of each part.", "made = made + part[0].upper() in the loop, and return made after it."],
            answer: "def initials(name):\n    made = \"\"\n    for part in name.split():\n        made = made + part[0].upper()\n    return made\n",
            ..NONE
        },
    ],
};

pub const ERRORS: Chapter = Chapter {
    title: "When things go wrong",
    project: false,
    steps: &[
        Step {
            id: "try",
            title: "Catch it",
            text: "Some errors come from the person who uses your program, not from you. Under try you put what may go wrong. Under except, what to do then. The program goes on instead of stopping.",
            shows: r#"try:
    n = int("seven")
except ValueError:
    print("Oops")"#,
            task: "Ask for a number and show its double. If it isn't a number, show: That is no number",
            start: "n = int(input(\"A number? \"))\nprint(n * 2)\n",
            must: &["try", "except"],
            typed: &["21", "banana"],
            hints: ["Put try: above the two lines, and push both to the right.", "Then except ValueError: at the left edge, and your print under it."],
            answer: "try:\n    n = int(input(\"A number? \"))\n    print(n * 2)\nexcept ValueError:\n    print(\"That is no number\")\n",
            ..NONE
        },
        Step {
            id: "again",
            title: "Ask until it fits",
            text: "while True goes on forever, until break jumps out of the loop. Together with try, that asks again and again until the answer is good.",
            shows: r#"while True:
    word = input("Say stop: ")
    if word == "stop":
        break"#,
            task: "Ask for an age until it is a number. Each time it isn't, show: Try again. At the end show: You are 12 (with the age that was typed).",
            start: "while True:\n    try:\n        age = int(input(\"Age? \"))\n        \n    except ValueError:\n        \n",
            must: &["while", "break", "except"],
            typed: &["12", "abc\n\n30"],
            hints: ["When int( ) works, the next line is reached: that is the place for break.", "Under except: print(\"Try again\"). The last print stands at the left edge, after the loop."],
            answer: "while True:\n    try:\n        age = int(input(\"Age? \"))\n        break\n    except ValueError:\n        print(\"Try again\")\nprint(\"You are\", age)\n",
            ..NONE
        },
        Step {
            id: "zero",
            title: "Something, or nothing",
            text: "Each kind of error has a name, the one Python shows. Dividing by zero is a ZeroDivisionError.\n\nNone means: nothing. A function can give it back when there is no answer.",
            shows: r#"try:
    print(1 / 0)
except ZeroDivisionError:
    print("not possible")"#,
            task: "Make a function called share that takes money and people and gives back money / people. When there are 0 people, it gives back None.",
            start: "def share(money, people):\n    \n",
            must: &["def share", "return"],
            tries: "\nprint(share(10, 4))\nprint(share(10, 0))\n",
            hints: ["With try and except, or with an if that asks about 0 first. Both are fine.", "return money / people in one place, return None in the other."],
            answer: "def share(money, people):\n    try:\n        return money / people\n    except ZeroDivisionError:\n        return None\n",
            ..NONE
        },
        Step {
            id: "bug2",
            title: "The quiet bug",
            text: "The nastiest bugs give no message at all: the program runs, and the answer is wrong.\n\nRun it, then press Step by step. You see each line and what is in every box. Find the moment it goes wrong.",
            shows: "# the average of 4, 8 and 6 is 6",
            task: "This should show the average, 6.0. Find the mistake and repair it.",
            start: "numbers = [4, 8, 6]\ntotal = 0\nfor n in numbers:\n    total = n\nprint(total / len(numbers))\n",
            must: &["for|sum", "len("],
            hints: ["Watch the box total while the loop turns. Does it grow?", "Line 4 throws the old total away. It should be total + n."],
            answer: "numbers = [4, 8, 6]\ntotal = 0\nfor n in numbers:\n    total = total + n\nprint(total / len(numbers))\n",
            ..NONE
        },
        Step {
            id: "bug3",
            title: "The quiet bug, part two",
            text: "return ends a function at once. That is handy, and a famous trap: inside a loop, it also ends the loop.",
            shows: "# has(\"fish\", [\"cat\", \"fish\"]) should be True",
            task: "The function only ever looks at the first thing in the list. Repair it.",
            start: "def has(what, things):\n    for thing in things:\n        if thing == what:\n            return True\n        else:\n            return False\n",
            must: &["def has", "return"],
            tries: "\nprint(has(\"fish\", [\"cat\", \"fish\"]))\nprint(has(\"cat\", [\"cat\", \"fish\"]))\nprint(has(\"dog\", [\"cat\", \"fish\"]))\n",
            hints: ["When may you say no? Only when you have looked at all of them.", "Take the else away, and put return False after the loop, under the for."],
            answer: "def has(what, things):\n    for thing in things:\n        if thing == what:\n            return True\n    return False\n",
            ..NONE
        },
    ],
};

pub const LISTS: Chapter = Chapter {
    title: "Smarter lists",
    project: false,
    steps: &[
        Step {
            id: "sorted",
            title: "In order",
            text: "sorted() gives you a new list in order: small to big, or A to Z. With reverse=True it is the other way round.",
            shows: r#"print(sorted([3, 1, 2]))
print(sorted(["b", "a"], reverse=True))"#,
            task: "Show the three best scores, the highest first, as a list.",
            start: "scores = [41, 87, 63, 92, 58]\n",
            must: &["sorted(|sort("],
            hints: ["Sort them the other way round first.", "best = sorted(scores, reverse=True), then take best[0:3]."],
            answer: "scores = [41, 87, 63, 92, 58]\nbest = sorted(scores, reverse=True)\nprint(best[0:3])\n",
            ..NONE
        },
        Step {
            id: "comp",
            title: "A list in one line",
            text: "Making a list out of another one is so common that Python has a short way. Read it aloud: n times 2, for each n in the list.\n\nYou can add an if at the end. range() works too: remember, range(1, 4) is 1, 2, 3.",
            shows: r#"print([n * 2 for n in range(1, 4)])
print([n for n in [1, 2, 3] if n > 1])"#,
            task: "Make a list of the squares (n * n) of 1 to 6 in this short way, with range(), and show it.",
            start: "squares = [ ]\nprint(squares)\n",
            must: &["for", "range("],
            hints: ["In the brackets: what you want, then for n in range(...)", "[n * n for n in range(1, 7)]"],
            answer: "squares = [n * n for n in range(1, 7)]\nprint(squares)\n",
            ..NONE
        },
        Step {
            id: "items",
            title: "Walk through pairs",
            text: "items() gives you the pairs of a dictionary, one after the other: the word, and what belongs to it.",
            shows: r#"ages = {"Ana": 12, "Ben": 9}
for name, age in ages.items():
    print(name, age)"#,
            task: "Show only what is sold out (0 left), one name per line.",
            start: "stock = {\"apple\": 3, \"kiwi\": 0, \"mango\": 7, \"plum\": 0}\n",
            must: &["for", "if"],
            hints: ["for name, left in stock.items():", "Then if left == 0: and show the name."],
            answer: "stock = {\"apple\": 3, \"kiwi\": 0, \"mango\": 7, \"plum\": 0}\nfor name, left in stock.items():\n    if left == 0:\n        print(name)\n",
            ..NONE
        },
        Step {
            id: "grid",
            title: "Lists in lists",
            text: "A list can hold lists. That makes a grid: a map, a board, a table. The first number picks the row, the second one the place in it.",
            shows: r#"grid = [[1, 2], [3, 4]]
print(grid[1][0])"#,
            task: "Show each row of the map as one word: ..# then .#. then #..",
            start: "world = [[\".\", \".\", \"#\"], [\".\", \"#\", \".\"], [\"#\", \".\", \".\"]]\n",
            must: &["for", "world"],
            hints: ["for row in world: gives you one small list each turn.", "\"\".join(row) glues its signs together with nothing between."],
            answer: "world = [[\".\", \".\", \"#\"], [\".\", \"#\", \".\"], [\"#\", \".\", \".\"]]\nfor row in world:\n    print(\"\".join(row))\n",
            ..NONE
        },
        Step {
            id: "stats",
            title: "Little program: your week",
            text: "sum(), max() and min() work on a whole list at once. index() tells you at which place something stands.",
            shows: r#"print(sum([1, 2, 3]))
print(["a", "b"].index("b"))"#,
            task: "Show three lines: the total number of steps, then the most steps in a day, then the name of that day.",
            start: "days = [\"Mon\", \"Tue\", \"Wed\", \"Thu\", \"Fri\"]\nsteps = [4200, 8100, 3900, 10500, 6000]\n",
            must: &["sum(|for", "max(|for"],
            hints: ["The first two are print(sum(steps)) and print(max(steps)).", "The day stands at the same place as the most steps: days[steps.index(max(steps))]"],
            answer: "days = [\"Mon\", \"Tue\", \"Wed\", \"Thu\", \"Fri\"]\nsteps = [4200, 8100, 3900, 10500, 6000]\nprint(sum(steps))\nprint(max(steps))\nprint(days[steps.index(max(steps))])\n",
            ..NONE
        },
    ],
};

pub const THINGS: Chapter = Chapter {
    title: "Things of your own",
    project: false,
    steps: &[
        Step {
            id: "class",
            title: "A plan for a thing",
            text: "A class is a plan for things of the same kind. __init__ (two underscores on each side) runs when you make one, and self is the thing itself.\n\nWhat you put in self.something stays with it.",
            shows: r#"class Cat:
    def __init__(self, name):
        self.name = name

tom = Cat("Tom")
print(tom.name)"#,
            task: "Make a class called Dog that keeps a name and an age.",
            start: "class Dog:\n    def __init__(self, name, age):\n        \n",
            must: &["class Dog", "self."],
            tries: "\nd = Dog(\"Rex\", 3)\nprint(d.name, d.age)\ne = Dog(\"Lola\", 7)\nprint(e.name, e.age, d.name)\n",
            hints: ["Two lines, one for the name and one for the age.", "self.name = name, and the same for age."],
            answer: "class Dog:\n    def __init__(self, name, age):\n        self.name = name\n        self.age = age\n",
            ..NONE
        },
        Step {
            id: "method",
            title: "What it can do",
            text: "A function inside a class belongs to the thing. It takes self first, so it can look at what the thing keeps. When you call it, you leave self out.",
            shows: r#"class Cat:
    def __init__(self, name):
        self.name = name
    def speak(self):
        print(self.name, "says meow")

Cat("Tom").speak()"#,
            task: "Give Dog a function called bark that shows: Rex says woof (with its own name).",
            start: "class Dog:\n    def __init__(self, name):\n        self.name = name\n",
            must: &["class Dog", "def bark", "self.name"],
            tries: "\nDog(\"Rex\").bark()\nDog(\"Lola\").bark()\n",
            hints: ["It stands under __init__, just as far from the left.", "def bark(self): and then print(self.name, \"says woof\")"],
            answer: "class Dog:\n    def __init__(self, name):\n        self.name = name\n    def bark(self):\n        print(self.name, \"says woof\")\n",
            ..NONE
        },
        Step {
            id: "money",
            title: "It changes over time",
            text: "What a thing keeps can change: self.count = self.count + 1. Every thing has its own, so two of them don't get mixed up.",
            shows: r#"class Counter:
    def __init__(self):
        self.count = 0
    def click(self):
        self.count = self.count + 1"#,
            task: "Make a class Bank with money that starts at 0, a function put(amount) that adds to it, and take(amount) that takes it away, but only when there is enough. If not, it shows: Not enough",
            start: "class Bank:\n    def __init__(self):\n        self.money = 0\n",
            must: &["class Bank", "def put", "def take", "if"],
            tries: "\nb = Bank()\nb.put(50)\nb.take(20)\nprint(b.money)\nb.take(100)\nprint(b.money)\nprint(Bank().money)\n",
            hints: ["put is one line: self.money = self.money + amount", "In take: if amount > self.money, show Not enough. Else take it away."],
            answer: "class Bank:\n    def __init__(self):\n        self.money = 0\n    def put(self, amount):\n        self.money = self.money + amount\n    def take(self, amount):\n        if amount > self.money:\n            print(\"Not enough\")\n        else:\n            self.money = self.money - amount\n",
            ..NONE
        },
        Step {
            id: "team",
            title: "Many of them",
            text: "Things go into lists like anything else. Walk through the list and ask each one.",
            shows: r#"for cat in [Cat("Tom"), Cat("Mia")]:
    cat.speak()"#,
            task: "Show the names of the players with at least 10 points, one per line.",
            start: "class Player:\n    def __init__(self, name, points):\n        self.name = name\n        self.points = points\n\nteam = [Player(\"Ana\", 12), Player(\"Ben\", 7), Player(\"Zoe\", 10)]\n",
            must: &["for", "if", ".points"],
            hints: ["for player in team: gives you one player each turn.", "if player.points >= 10: then show player.name."],
            answer: "class Player:\n    def __init__(self, name, points):\n        self.name = name\n        self.points = points\n\nteam = [Player(\"Ana\", 12), Player(\"Ben\", 7), Player(\"Zoe\", 10)]\nfor player in team:\n    if player.points >= 10:\n        print(player.name)\n",
            ..NONE
        },
        Step {
            id: "pet",
            title: "Little program: a pet",
            text: "Momo is made like this too: a thing that keeps how it feels, and a few things it can do. Now make a small one of your own.",
            shows: "pet.hunger = 5   # you can look at it from outside",
            task: "Make a class Pet with hunger, starting at 5. feed() makes it 3 less, but never below 0. play() makes it 2 more. mood() gives back hungry when hunger is above 5, else happy.",
            start: "class Pet:\n    def __init__(self):\n        self.hunger = 5\n",
            must: &["class Pet", "def feed", "def play", "def mood", "return"],
            tries: "\np = Pet()\nprint(p.mood())\np.play()\nprint(p.hunger, p.mood())\np.feed()\np.feed()\np.feed()\nprint(p.hunger, p.mood())\n",
            hints: ["In feed, take 3 away, then: if self.hunger < 0, put it back to 0.", "mood asks if self.hunger > 5 and returns \"hungry\", otherwise \"happy\"."],
            answer: "class Pet:\n    def __init__(self):\n        self.hunger = 5\n    def feed(self):\n        self.hunger = self.hunger - 3\n        if self.hunger < 0:\n            self.hunger = 0\n    def play(self):\n        self.hunger = self.hunger + 2\n    def mood(self):\n        if self.hunger > 5:\n            return \"hungry\"\n        return \"happy\"\n",
            ..NONE
        },
    ],
};

// —— Projects ——

const HANG1: &str = r#"word = "panda"
guessed = ["a", "n"]

shown = ""
for letter in word:
    if letter in guessed:
        shown = shown + letter
    else:
        shown = shown + "_"
print(shown)
"#;
const HANG2: &str = r#"def show(word, guessed):
    shown = ""
    for letter in word:
        if letter in guessed:
            shown = shown + letter
        else:
            shown = shown + "_"
    return shown

word = "panda"
guessed = []
print(show(word, guessed))
"#;
const HANG3: &str = r#"def show(word, guessed):
    shown = ""
    for letter in word:
        if letter in guessed:
            shown = shown + letter
        else:
            shown = shown + "_"
    return shown

word = "panda"
guessed = []
while "_" in show(word, guessed):
    print(show(word, guessed))
    letter = input("A letter? ")
    guessed.append(letter)
print("You found it:", word)
"#;
const HANG4: &str = r#"def show(word, guessed):
    shown = ""
    for letter in word:
        if letter in guessed:
            shown = shown + letter
        else:
            shown = shown + "_"
    return shown

word = "panda"
guessed = []
lives = 5
while "_" in show(word, guessed) and lives > 0:
    print(show(word, guessed))
    letter = input("A letter? ")
    guessed.append(letter)
    if letter not in word:
        lives = lives - 1
        print("Wrong! Lives:", lives)
if lives > 0:
    print("You found it:", word)
else:
    print("The word was:", word)
"#;
const HANG5: &str = r#"def show(word, guessed):
    shown = ""
    for letter in word:
        if letter in guessed:
            shown = shown + letter
        else:
            shown = shown + "_"
    return shown

word = "panda"
guessed = []
lives = 5
while "_" in show(word, guessed) and lives > 0:
    print(show(word, guessed))
    letter = input("A letter? ")
    if letter in guessed:
        print("Already tried")
        continue
    guessed.append(letter)
    if letter not in word:
        lives = lives - 1
        print("Wrong! Lives:", lives)
if lives > 0:
    print("You found it:", word)
else:
    print("The word was:", word)
"#;

pub const HANGMAN: Chapter = Chapter {
    title: "Hangman",
    project: true,
    steps: &[
        Step {
            id: "hang1",
            title: "Hide the word",
            text: "A real game, in five steps. Your program grows: each step goes on with what you wrote in the one before.\n\nFirst: show the word, but only the letters that were guessed. The others become _.",
            shows: r#"shown = ""
shown = shown + "a"
shown = shown + "_""#,
            task: "With the word panda, and a and n already guessed, show: _an_a",
            start: "word = \"panda\"\nguessed = [\"a\", \"n\"]\n",
            must: &["for", "if", "guessed"],
            hints: ["Start with an empty shown, and walk through the word letter by letter.", "if letter in guessed: glue the letter, else glue \"_\". Show it after the loop."],
            answer: HANG1,
            ..NONE
        },
        Step {
            id: "hang2",
            title: "Make it an order",
            text: "You will need this again and again, so it becomes a function. The lines you have go inside, pushed to the right, and return takes the place of print.",
            shows: r#"def show(word, guessed):
    shown = ""
    ...
    return shown"#,
            task: "Make a function show(word, guessed) that gives back the hidden word. I will try it with other words too.",
            start: HANG1,
            carry: true,
            must: &["def show", "return"],
            tries: "\nprint(show(\"panda\", [\"p\"]))\nprint(show(\"kiwi\", [\"i\", \"x\"]))\nprint(show(\"sun\", []))\n",
            hints: ["Put def show(word, guessed): on top. Mark the lines and press Tab: they all move right.", "return shown stands under the for, not inside it."],
            answer: HANG2,
            ..NONE
        },
        Step {
            id: "hang3",
            title: "Let them guess",
            text: "Now the game itself. As long as there is a _ in the hidden word, show it, ask for a letter, and remember that letter.",
            shows: r#"while "_" in show(word, guessed):
    ..."#,
            task: "Start with nothing guessed. Each turn: show the hidden word, ask for a letter, add it to guessed. When all is found, show: You found it: panda",
            start: HANG2,
            carry: true,
            must: &["while", "input", "append|+"],
            typed: &["p\na\nn\nd", "x\nd\na\nn\np"],
            hints: ["In the loop: print(show(word, guessed)), then letter = input(\"A letter? \"), then guessed.append(letter).", "Only the last print stands after the loop: print(\"You found it:\", word)"],
            answer: HANG3,
            ..NONE
        },
        Step {
            id: "hang4",
            title: "Five lives",
            text: "A game you can't lose is no game. The loop now has two reasons to stop: the word is found, or no lives are left.\n\nand between two questions means: both must be true.",
            shows: r#"if letter not in word:
    lives = lives - 1"#,
            task: "Start with 5 lives. A wrong letter costs one, and shows: Wrong! Lives: 4. When none are left the game ends with: The word was: panda",
            start: HANG3,
            carry: true,
            must: &["while", "lives", "if"],
            typed: &["p\na\nx\nn\nd", "q\nw\ne\nr\nt"],
            hints: ["The while becomes: while \"_\" in show(word, guessed) and lives > 0:", "After the loop, if lives > 0 they found it, else show the word."],
            answer: HANG4,
            ..NONE
        },
        Step {
            id: "hang5",
            title: "Be fair",
            text: "Somebody types the same letter twice. That shouldn't cost a life.\n\ncontinue jumps straight to the next turn of the loop.\n\nWhen it works, take it to Free play and let the computer choose: import random, then word = random.choice([\"panda\", \"bamboo\", \"river\"]).",
            shows: r#"if n in seen:
    continue"#,
            task: "When a letter was already guessed, show: Already tried. Nothing else happens in that turn.",
            start: HANG4,
            carry: true,
            must: &["while", "if", "guessed"],
            typed: &["p\np\na\nn\nd", "x\nx\nx\ny\nz\nq\nw"],
            hints: ["Ask right after the input, before you add the letter to guessed.", "if letter in guessed: show Already tried, then continue."],
            answer: HANG5,
            ..NONE
        },
    ],
};

const SECRET1: &str = r#"alphabet = "abcdefghijklmnopqrstuvwxyz"

def shift(letter, by):
    place = alphabet.index(letter) + by
    return alphabet[place % 26]
"#;
const SECRET2: &str = r#"alphabet = "abcdefghijklmnopqrstuvwxyz"

def shift(letter, by):
    place = alphabet.index(letter) + by
    return alphabet[place % 26]

def secret(text, by):
    made = ""
    for letter in text:
        made = made + shift(letter, by)
    return made
"#;
const SECRET3: &str = r#"alphabet = "abcdefghijklmnopqrstuvwxyz"

def shift(letter, by):
    if letter not in alphabet:
        return letter
    place = alphabet.index(letter) + by
    return alphabet[place % 26]

def secret(text, by):
    made = ""
    for letter in text:
        made = made + shift(letter, by)
    return made
"#;
const SECRET4: &str = r#"alphabet = "abcdefghijklmnopqrstuvwxyz"

def shift(letter, by):
    if letter not in alphabet:
        return letter
    place = alphabet.index(letter) + by
    return alphabet[place % 26]

def secret(text, by):
    made = ""
    for letter in text:
        made = made + shift(letter, by)
    return made

text = input("Text? ")
key = int(input("Key? "))
print(secret(text, key))
"#;

pub const SECRETS: Chapter = Chapter {
    title: "Secret messages",
    project: true,
    steps: &[
        Step {
            id: "secret1",
            title: "One letter further",
            text: "Julius Caesar wrote secret letters by moving every letter of the alphabet a few places on: a becomes d, b becomes e.\n\nindex() tells you the place of a letter. After z it starts again at a, and % 26 does exactly that.",
            shows: r#"print("abcd".index("c"))
print(27 % 26)"#,
            task: "Make a function shift(letter, by) that gives back the letter that many places on. y moved by 3 is b.",
            start: "alphabet = \"abcdefghijklmnopqrstuvwxyz\"\n\ndef shift(letter, by):\n    \n",
            must: &["def shift", "return", "%|if"],
            tries: "\nprint(shift(\"a\", 3))\nprint(shift(\"y\", 3))\nprint(shift(\"d\", -3))\n",
            hints: ["First the new place: alphabet.index(letter) + by", "Then return alphabet[place % 26]"],
            answer: SECRET1,
            ..NONE
        },
        Step {
            id: "secret2",
            title: "A whole word",
            text: "One function may use another. That is how big programs are made: small orders that call each other.",
            shows: r#"made = made + shift(letter, by)"#,
            task: "Add a function secret(text, by) that moves every letter of a word. hello moved by 3 is khoor.",
            start: SECRET1,
            carry: true,
            must: &["def secret", "shift(", "return"],
            tries: "\nprint(secret(\"hello\", 3))\nprint(secret(\"xyz\", 1))\n",
            hints: ["Start with an empty made and walk through the text.", "Each turn glue shift(letter, by) to it, and return made at the end."],
            answer: SECRET2,
            ..NONE
        },
        Step {
            id: "secret3",
            title: "Spaces stay spaces",
            text: "Try secret(\"hi you\", 3): Python stops, because a space isn't in the alphabet. What isn't a letter should simply stay as it is.",
            shows: r#"if "!" not in alphabet:
    print("no letter")"#,
            task: "Make it work for whole sentences: spaces, points and capitals stay unchanged.",
            start: SECRET2,
            carry: true,
            must: &["def secret", "if|isalpha("],
            tries: "\nprint(secret(\"meet me at noon.\", 5))\nprint(secret(\"Hi, you!\", 1))\n",
            hints: ["The best place is at the start of shift.", "if letter not in alphabet: return letter"],
            answer: SECRET3,
            ..NONE
        },
        Step {
            id: "secret4",
            title: "Write to a friend",
            text: "The last part: ask for the text and the key. And the best thing is that you need nothing more to read a secret: the same key with a minus in front brings the words back.",
            shows: r#"key = int(input("Key? "))"#,
            task: "Ask for the text first, then for the key, and show the secret text.",
            start: SECRET3,
            carry: true,
            must: &["input", "int(", "secret("],
            typed: &["meet me at noon\n4", "qiix qi ex rssr\n-4"],
            hints: ["Two inputs at the left edge, under the functions. The key has to be a number.", "print(secret(text, key))"],
            answer: SECRET4,
            ..NONE
        },
    ],
};

const HUNT1: &str = r#"rooms = {
    "hall": {"north": "garden", "east": "kitchen"},
    "kitchen": {"west": "hall"},
    "garden": {"south": "hall"},
}
here = "hall"

print("You are in the", here)
for way in rooms[here]:
    print("You can go", way)
"#;
const HUNT2: &str = r#"rooms = {
    "hall": {"north": "garden", "east": "kitchen"},
    "kitchen": {"west": "hall"},
    "garden": {"south": "hall"},
}
here = "hall"

while here != "garden":
    print("You are in the", here)
    for way in rooms[here]:
        print("You can go", way)
    way = input("Where to? ")
    here = rooms[here][way]
print("You found the garden!")
"#;
const HUNT3: &str = r#"rooms = {
    "hall": {"north": "garden", "east": "kitchen"},
    "kitchen": {"west": "hall"},
    "garden": {"south": "hall"},
}
here = "hall"

while here != "garden":
    print("You are in the", here)
    for way in rooms[here]:
        print("You can go", way)
    way = input("Where to? ")
    if way in rooms[here]:
        here = rooms[here][way]
    else:
        print("There is only a wall")
print("You found the garden!")
"#;
const HUNT4: &str = r#"rooms = {
    "hall": {"north": "garden", "east": "kitchen"},
    "kitchen": {"west": "hall"},
    "garden": {"south": "hall"},
}
here = "hall"
key = False

while here != "garden":
    print("You are in the", here)
    if here == "kitchen" and not key:
        key = True
        print("You take the key")
    for way in rooms[here]:
        print("You can go", way)
    way = input("Where to? ")
    if way not in rooms[here]:
        print("There is only a wall")
    elif rooms[here][way] == "garden" and not key:
        print("The door is locked")
    else:
        here = rooms[here][way]
print("You found the garden!")
"#;

pub const HUNT: Chapter = Chapter {
    title: "The locked garden",
    project: true,
    steps: &[
        Step {
            id: "hunt1",
            title: "A map",
            text: "An adventure made of words. The map is a dictionary of rooms, and each room is a dictionary too: which way leads where.\n\nrooms[here] gives you the ways out of the room you are in.",
            shows: r#"print(rooms["hall"]["north"])"#,
            task: "Show: You are in the hall. Then, for each way out, a line like: You can go north",
            start: "rooms = {\n    \"hall\": {\"north\": \"garden\", \"east\": \"kitchen\"},\n    \"kitchen\": {\"west\": \"hall\"},\n    \"garden\": {\"south\": \"hall\"},\n}\nhere = \"hall\"\n\n",
            must: &["for", "rooms[", "here"],
            hints: ["The first print shows the words and the box here.", "for way in rooms[here]: walks through the ways out."],
            answer: HUNT1,
            ..NONE
        },
        Step {
            id: "hunt2",
            title: "Walk around",
            text: "To move, you put another room in here. The map knows which one: rooms[here][way].\n\nThe walk goes on until you are in the garden.",
            shows: r#"here = rooms[here][way]"#,
            task: "Repeat it all until you are in the garden: show the room and the ways, ask, and go there. At the end show: You found the garden!",
            start: HUNT1,
            carry: true,
            must: &["while", "input", "here"],
            typed: &["north", "east\nwest\nnorth"],
            hints: ["while here != \"garden\": and everything you have goes inside it, pushed to the right.", "Then way = input(\"Where to? \") and here = rooms[here][way]"],
            answer: HUNT2,
            ..NONE
        },
        Step {
            id: "hunt3",
            title: "Walls",
            text: "Type something that isn't there, like up, and the program stops with a KeyError. A game should never do that.",
            shows: r#"if way in rooms[here]:
    ..."#,
            task: "When there is no such way, show: There is only a wall. And stay where you are.",
            start: HUNT2,
            carry: true,
            must: &["while", "if"],
            typed: &["up\nnorth", "east\nnorth\nwest\nnorth"],
            hints: ["Ask before you move: is this way in rooms[here]?", "If so, here = rooms[here][way]. Else, the wall."],
            answer: HUNT3,
            ..NONE
        },
        Step {
            id: "hunt4",
            title: "The key",
            text: "Now a secret. The garden is locked, and the key lies in the kitchen. A box that is only True or False remembers whether you have it.\n\nLater, in Free play, make the house bigger. Only the map has to change.",
            shows: r#"key = False
if not key:
    print("no key yet")"#,
            task: "key starts as False. The first time you are in the kitchen, right after its name, show: You take the key. Going to the garden without it shows: The door is locked",
            start: HUNT3,
            carry: true,
            must: &["key", "if", "while"],
            typed: &["north\neast\nwest\nnorth", "east\nwest\neast\nwest\nup\nnorth"],
            hints: ["After the first print: if here == \"kitchen\" and not key: then key = True, and tell it.", "There are three cases now: no such way, the garden without the key, and everything else, where you move."],
            answer: HUNT4,
            ..NONE
        },
    ],
};

const XO1: &str = r#"def draw(board):
    print(board[0], board[1], board[2])
    print(board[3], board[4], board[5])
    print(board[6], board[7], board[8])
"#;
const XO2: &str = r#"def draw(board):
    print(board[0], board[1], board[2])
    print(board[3], board[4], board[5])
    print(board[6], board[7], board[8])

def place(board, spot, sign):
    if board[spot] != ".":
        return False
    board[spot] = sign
    return True
"#;
const XO3: &str = r#"def draw(board):
    print(board[0], board[1], board[2])
    print(board[3], board[4], board[5])
    print(board[6], board[7], board[8])

def place(board, spot, sign):
    if board[spot] != ".":
        return False
    board[spot] = sign
    return True

board = ["."] * 9
sign = "X"
turns = 0
while turns < 9:
    draw(board)
    spot = int(input(sign + ", 1 to 9? ")) - 1
    if not place(board, spot, sign):
        print("Taken")
        continue
    turns = turns + 1
    if sign == "X":
        sign = "O"
    else:
        sign = "X"
draw(board)
"#;
const XO4: &str = r#"def draw(board):
    print(board[0], board[1], board[2])
    print(board[3], board[4], board[5])
    print(board[6], board[7], board[8])

def place(board, spot, sign):
    if board[spot] != ".":
        return False
    board[spot] = sign
    return True

def wins(board, sign):
    lines = [(0, 1, 2), (3, 4, 5), (6, 7, 8), (0, 3, 6), (1, 4, 7), (2, 5, 8), (0, 4, 8), (2, 4, 6)]
    for a, b, c in lines:
        if board[a] == sign and board[b] == sign and board[c] == sign:
            return True
    return False

board = ["."] * 9
sign = "X"
turns = 0
while turns < 9:
    draw(board)
    spot = int(input(sign + ", 1 to 9? ")) - 1
    if not place(board, spot, sign):
        print("Taken")
        continue
    turns = turns + 1
    if sign == "X":
        sign = "O"
    else:
        sign = "X"
draw(board)
"#;
const XO5: &str = r#"def draw(board):
    print(board[0], board[1], board[2])
    print(board[3], board[4], board[5])
    print(board[6], board[7], board[8])

def place(board, spot, sign):
    if board[spot] != ".":
        return False
    board[spot] = sign
    return True

def wins(board, sign):
    lines = [(0, 1, 2), (3, 4, 5), (6, 7, 8), (0, 3, 6), (1, 4, 7), (2, 5, 8), (0, 4, 8), (2, 4, 6)]
    for a, b, c in lines:
        if board[a] == sign and board[b] == sign and board[c] == sign:
            return True
    return False

board = ["."] * 9
sign = "X"
turns = 0
winner = ""
while turns < 9 and winner == "":
    draw(board)
    spot = int(input(sign + ", 1 to 9? ")) - 1
    if not place(board, spot, sign):
        print("Taken")
        continue
    turns = turns + 1
    if wins(board, sign):
        winner = sign
    if sign == "X":
        sign = "O"
    else:
        sign = "X"
draw(board)
if winner == "":
    print("Nobody wins")
else:
    print(winner, "wins!")
"#;

pub const NOUGHTS: Chapter = Chapter {
    title: "Noughts and crosses",
    project: true,
    steps: &[
        Step {
            id: "xo1",
            title: "The board",
            text: "A game for two, the biggest program here. The board is one list of nine signs. A point means: still free.\n\nThe places are numbered 0 to 8, row by row.",
            shows: r#"board = ["."] * 9
print(board[0], board[1], board[2])"#,
            task: "Make a function draw(board) that shows the nine signs in three rows, with spaces between.",
            start: "def draw(board):\n    \n",
            must: &["def draw", "print"],
            tries: "\ndraw([\".\"] * 9)\ndraw([\"X\", \"O\", \"X\", \".\", \"O\", \".\", \".\", \"X\", \".\"])\n",
            hints: ["Three prints, one for each row.", "The second row is print(board[3], board[4], board[5])."],
            answer: XO1,
            ..NONE
        },
        Step {
            id: "xo2",
            title: "Put a sign",
            text: "You may only put your sign where it is free. The function does it when it can, and tells whether it did: True or False.",
            shows: r#"board[4] = "X"   # the middle"#,
            task: "Add a function place(board, spot, sign). If the spot is free it puts the sign there and gives back True. If not, it changes nothing and gives back False.",
            start: XO1,
            carry: true,
            must: &["def place", "if", "return"],
            tries: "\nb = [\".\"] * 9\nprint(place(b, 4, \"X\"))\nprint(place(b, 4, \"O\"))\nprint(place(b, 0, \"O\"))\nprint(b)\n",
            hints: ["Free means: board[spot] is a point.", "if board[spot] != \".\": return False. After that, put the sign and return True."],
            answer: XO2,
            ..NONE
        },
        Step {
            id: "xo3",
            title: "Taking turns",
            text: "Nine turns, X begins, and after each good move it is the other one's turn. People count from 1, so take 1 away from what they type.",
            shows: r#"if sign == "X":
    sign = "O"
else:
    sign = "X""#,
            task: "Until 9 signs are placed: draw the board, ask for a spot from 1 to 9, and place the sign. If it isn't free, show Taken; then the same player goes again (the board is drawn again too). Draw the full board at the end.",
            start: XO2,
            carry: true,
            must: &["while|for", "input", "place(", "draw("],
            typed: &["1\n2\n3\n5\n4\n6\n8\n7\n9", "1\n1\n2\n3\n5\n4\n6\n8\n7\n9"],
            hints: ["A box turns starts at 0 and grows only when place gave True.", "if not place(board, spot, sign): show Taken, then continue. After that, count the turn and swap the sign."],
            answer: XO3,
            ..NONE
        },
        Step {
            id: "xo4",
            title: "Three in a row",
            text: "There are eight ways to win: three rows, three columns, two diagonals. Write them down as groups of three places, and look at each one.\n\nYou don't have to play a whole game to try it: press Run, then Stop, and I look at your function.",
            shows: r#"for a, b, c in [(0, 1, 2), (0, 4, 8)]:
    print(a, b, c)"#,
            task: "Add a function wins(board, sign) above your game. It gives back True when that sign has three in a row, otherwise False.",
            start: XO3,
            carry: true,
            must: &["def wins", "return"],
            typed: &["1\n2\n3\n5\n4\n6\n8\n7\n9"],
            tries: "\nprint(wins([\"X\", \"X\", \"X\", \"O\", \"O\", \".\", \".\", \".\", \".\"], \"X\"))\nprint(wins([\"X\", \"X\", \"X\", \"O\", \"O\", \".\", \".\", \".\", \".\"], \"O\"))\nprint(wins([\"O\", \"X\", \".\", \"O\", \"X\", \"X\", \"O\", \".\", \".\"], \"O\"))\nprint(wins([\"O\", \"X\", \"X\", \".\", \"X\", \"O\", \"X\", \"O\", \".\"], \"X\"))\nprint(wins([\".\"] * 9, \"X\"))\n",
            hints: ["All eight: (0,1,2) (3,4,5) (6,7,8) (0,3,6) (1,4,7) (2,5,8) (0,4,8) (2,4,6)", "If all three places have the sign, return True. return False comes after the loop."],
            answer: XO4,
            ..NONE
        },
        Step {
            id: "xo5",
            title: "And the winner is",
            text: "Everything is there. Now the game has to stop as soon as somebody wins. After this, call a friend and play!",
            shows: r#"winner = ""
while turns < 9 and winner == "":
    ..."#,
            task: "Stop as soon as somebody has three in a row. Draw the board, then show: X wins! (or O wins!). If all nine are full without that, show: Nobody wins",
            start: XO4,
            carry: true,
            must: &["wins(", "while|for", "if"],
            typed: &["1\n4\n2\n5\n3", "1\n4\n2\n5\n9\n6", "1\n2\n3\n5\n4\n6\n8\n7\n9"],
            hints: ["Right after a sign is placed, and before you swap: if wins(board, sign): winner = sign", "After the loop, draw the board, then ask whether winner is still empty."],
            answer: XO5,
            ..NONE
        },
    ],
};
