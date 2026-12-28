//! Learning Python from zero: chapters of five small steps, then projects (`more.rs`). Each step explains one thing,
//! shows it, and asks for a few lines. What is right is decided by running: your program must
//! say what the model answer says, for the same input, and use what the step is about.

pub struct Step {
    pub id: &'static str,
    pub title: &'static str,
    /// a few plain sentences
    pub text: &'static str,
    /// what it looks like, in code
    pub shows: &'static str,
    /// what to do
    pub task: &'static str,
    /// what stands in the editor at first
    pub start: &'static str,
    /// words the program must have in it (one of those between "|")
    pub must: &'static [&'static str],
    /// what is typed when it asks, one run for each (none: one run, nothing typed)
    pub typed: &'static [&'static str],
    /// lines added under your program to try it (functions)
    pub tries: &'static str,
    /// any words of your own are fine, as long as it says something
    pub free: bool,
    pub hints: [&'static str; 2],
    pub answer: &'static str,
    /// goes on with the program you wrote in the step before (`start` is what it could look like)
    pub carry: bool,
}

pub struct Chapter {
    pub title: &'static str,
    /// one program that grows, step by step
    pub project: bool,
    pub steps: &'static [Step],
}

pub const NONE: Step = Step { id: "", title: "", text: "", shows: "", task: "", start: "", must: &[], typed: &[], tries: "", free: false, hints: ["", ""], answer: "", carry: false };

pub const CHAPTERS: &[Chapter] = &[
    Chapter {
        title: "Hello, computer",
        project: false,
        steps: &[
            Step {
                id: "hello",
                title: "Say something",
                text: "A program is a list of orders. The computer does them one by one, from top to bottom.\n\nThe order print shows words on the screen. The words go between quotes, and the whole goes between round brackets.",
                shows: "print(\"Good morning\")",
                task: "Make the computer say exactly: Hello, world!",
                start: "# Write your order under this line, then press Run\n",
                must: &["print"],
                hints: ["Copy the example, then change only what is between the quotes.", "It starts with print(\" and ends with \"). Capital H, a comma, and an exclamation mark at the end."],
                answer: "print(\"Hello, world!\")\n",
                ..NONE
            },
            Step {
                id: "lines",
                title: "One order per line",
                text: "Each print starts a new line on the screen. Three orders under each other give three lines.",
                shows: "print(\"One\")\nprint(\"Two\")",
                task: "Show three lines: Ready, then Steady, then Go!",
                start: "print(\"Ready\")\n",
                must: &["print"],
                hints: ["You need three print orders, each on its own line.", "The second one is print(\"Steady\"). Now the third."],
                answer: "print(\"Ready\")\nprint(\"Steady\")\nprint(\"Go!\")\n",
                ..NONE
            },
            Step {
                id: "bug1",
                title: "Your first bug",
                text: "Everybody makes mistakes in code, all the time. Python stops and tells you on which line it got lost.\n\nReading that message calmly is half of programming.",
                shows: "print(\"Quotes open, and quotes close\")",
                task: "Press Run and read the message. Then repair both lines so that they show: I found it, and: I fixed it",
                start: "print(\"I found it)\nprint(I fixed it\")\n",
                must: &["print"],
                hints: ["In line 1, look at the end of the words. In line 2, look at their beginning.", "Quotes always come in twos: one before the words, one after."],
                answer: "print(\"I found it\")\nprint(\"I fixed it\")\n",
                ..NONE
            },
            Step {
                id: "comments",
                title: "Notes for yourself",
                text: "After a # Python stops reading. Use it to leave notes, or to switch a line off without deleting it.",
                shows: "# this is only for people\nprint(\"This is for the computer\")",
                task: "Switch off the line that says something rude. Keep it in the program, with a # in front.",
                start: "print(\"You are doing great\")\nprint(\"You are a potato\")\nprint(\"Keep going\")\n",
                must: &["#", "potato"],
                hints: ["You don't need to delete anything.", "Put a # at the very beginning of line 2."],
                answer: "print(\"You are doing great\")\n# print(\"You are a potato\")\nprint(\"Keep going\")\n",
                ..NONE
            },
            Step {
                id: "about-me",
                title: "Your own words",
                text: "One print can show several things: put a comma between them, and Python adds a space.\n\nNumbers need no quotes.",
                shows: "print(\"I have\", 2, \"cats\")",
                task: "Introduce yourself in at least two lines. Use a comma inside one of your prints.",
                start: "print(\"My name is\", \"...\")\n",
                must: &["print", ","],
                free: true,
                hints: ["Change the dots into your name, then write a second print.", "For example: print(\"I am\", 20, \"years old\")"],
                answer: "print(\"My name is\", \"Momo\")\nprint(\"I eat\", 3, \"bamboo sticks a day\")\n",
                ..NONE
            },
        ],
    },
    Chapter {
        title: "Boxes with names",
        project: false,
        steps: &[
            Step {
                id: "variable",
                title: "Put it in a box",
                text: "A variable is a box with a name on it. The = sign puts something in the box.\n\nAfterwards you use the name, without quotes, and Python takes what is inside.",
                shows: "animal = \"panda\"\nprint(\"I like the\", animal)",
                task: "Make a box called city with \"Paris\" in it, then show: I live in Paris. Use the box in your print.",
                start: "city = \n",
                must: &["city =|city=", "print"],
                hints: ["First line: the name, then =, then \"Paris\" in quotes.", "Second line: print(\"I live in\", city), with no quotes around city."],
                answer: "city = \"Paris\"\nprint(\"I live in\", city)\n",
                ..NONE
            },
            Step {
                id: "change",
                title: "Boxes can change",
                text: "Put something new in a box and the old thing is gone. You may even use the box to work out its new value: Python first does the right side, then puts it in the box.",
                shows: "lives = 3\nlives = lives - 1\nprint(lives)",
                task: "The score starts at 10. Add 5 to it with the box itself, then show it.",
                start: "score = 10\n\nprint(score)\n",
                must: &["score = score|score=score|score +=|score+="],
                hints: ["The missing line goes between the two others.", "It looks like the example, with score and + 5."],
                answer: "score = 10\nscore = score + 5\nprint(score)\n",
                ..NONE
            },
            Step {
                id: "fstring",
                title: "Words with holes",
                text: "Put an f before the quotes and you can leave holes in your words, between curly brackets. Python fills them with your boxes.",
                shows: "name = \"Lea\"\nprint(f\"Hi {name}, welcome!\")",
                task: "Show: Momo has 4 paws. Use an f and both boxes.",
                start: "pet = \"Momo\"\npaws = 4\n",
                must: &["f\"|f'", "{pet}", "{paws}"],
                hints: ["The words are {pet} has {paws} paws, in quotes with an f in front.", "print(f\"{pet} has ... paws\"): fill in the second hole."],
                answer: "pet = \"Momo\"\npaws = 4\nprint(f\"{pet} has {paws} paws\")\n",
                ..NONE
            },
            Step {
                id: "input",
                title: "Ask a question",
                text: "The order input asks something and waits until you type an answer and press Enter. The answer goes in a box.\n\nWhen it waits, type in the line under the results.",
                shows: "color = input(\"Favorite color? \")\nprint(\"Nice,\", color)",
                task: "Ask for a name, then say hello to it, like this: Hello Sam",
                start: "name = input(\"What is your name? \")\n",
                must: &["input", "print"],
                typed: &["Sam", "Nina"],
                hints: ["The first line is already right. One print is missing.", "Show the word Hello and the box called name, with a comma between."],
                answer: "name = input(\"What is your name? \")\nprint(\"Hello\", name)\n",
                ..NONE
            },
            Step {
                id: "swap",
                title: "Swap two boxes",
                text: "Here is a little puzzle programmers love. If you put b into a, what was in a is lost. So keep it somewhere first.",
                shows: "keep = a   # a spare box",
                task: "Swap what is in left and right, so that it shows: tea coffee. Don't change the first two lines.",
                start: "left = \"coffee\"\nright = \"tea\"\n\n# swap them here\n\nprint(left, right)\n",
                must: &["left = \"coffee\"|left = 'coffee'", "print(left, right)"],
                hints: ["You need a third box to remember what was in left.", "keep = left, then left = right, then one more line."],
                answer: "left = \"coffee\"\nright = \"tea\"\n\nkeep = left\nleft = right\nright = keep\n\nprint(left, right)\n",
                ..NONE
            },
        ],
    },
    Chapter {
        title: "Numbers",
        project: false,
        steps: &[
            Step {
                id: "math",
                title: "A big calculator",
                text: "Python counts with + and -, with * for times and / for divided by. As in school, * and / go first, and brackets go before everything.",
                shows: "print(2 + 3 * 4)\nprint((2 + 3) * 4)",
                task: "A cinema ticket costs 9 and popcorn costs 4. Work out what 3 friends pay when each takes both, and show it.",
                start: "ticket = 9\npopcorn = 4\nfriends = 3\n",
                must: &["*", "friends", "ticket", "popcorn"],
                hints: ["One friend pays ticket + popcorn. Then times friends.", "Without brackets only the popcorn is multiplied."],
                answer: "ticket = 9\npopcorn = 4\nfriends = 3\nprint((ticket + popcorn) * friends)\n",
                ..NONE
            },
            Step {
                id: "int",
                title: "Words are not numbers",
                text: "What input gives you is always words, even when you type 7. And \"7\" + \"7\" makes 77.\n\nint() turns words into a whole number, float() into one with a point.",
                shows: "age = int(input(\"Your age? \"))\nprint(age + 1)",
                task: "Ask for a number and show its double.",
                start: "n = input(\"A number? \")\nprint(n * 2)\n",
                must: &["int(|float("],
                typed: &["7", "50"],
                hints: ["Run it first and type 7. What comes out?", "Put int( ) around the whole input."],
                answer: "n = int(input(\"A number? \"))\nprint(n * 2)\n",
                ..NONE
            },
            Step {
                id: "rest",
                title: "What is left over",
                text: "// divides and keeps the whole part only. % gives what is left over.\n\nSo n % 2 is 0 for an even number, and 1 for an odd one.",
                shows: "print(17 // 5)\nprint(17 % 5)",
                task: "You have 50 sweets for 8 children. Show how many each one gets, then, on the next line, how many are left.",
                start: "sweets = 50\nchildren = 8\n",
                must: &["//", "%"],
                hints: ["Two prints: one with //, one with %.", "The first is print(sweets // children)."],
                answer: "sweets = 50\nchildren = 8\nprint(sweets // children)\nprint(sweets % children)\n",
                ..NONE
            },
            Step {
                id: "round",
                title: "Prices and points",
                text: "Computers write numbers with a point, never a comma: 3.5.\n\nround(x, 2) keeps two digits after the point, as for money.",
                shows: "print(round(10 / 3, 2))",
                task: "A meal of 47 is shared by 3 people. Show what each one pays, with two digits after the point.",
                start: "meal = 47\npeople = 3\n",
                must: &["round|:.2f", "/"],
                hints: ["First divide, then round what comes out.", "round( ... , 2) with the division in place of the dots, inside a print."],
                answer: "meal = 47\npeople = 3\nprint(round(meal / people, 2))\n",
                ..NONE
            },
            Step {
                id: "minutes",
                title: "Project: film time",
                text: "Your first small useful program. You know everything it needs: input, int, // and %, and an f with holes.",
                shows: "135 minutes\n# is 2 h 15 min",
                task: "Ask how many minutes a film lasts, then show it as hours and minutes, like: 2 h 15 min",
                start: "minutes = int(input(\"How many minutes? \"))\n",
                must: &["//", "%", "input"],
                typed: &["135", "61", "45"],
                hints: ["One hour has 60 minutes. // 60 gives the hours, % 60 the minutes left.", "Put them in two boxes, hours and rest, then print(f\"{hours} h ...\")."],
                answer: "minutes = int(input(\"How many minutes? \"))\nhours = minutes // 60\nrest = minutes % 60\nprint(f\"{hours} h {rest} min\")\n",
                ..NONE
            },
        ],
    },
    Chapter {
        title: "Choices",
        project: false,
        steps: &[
            Step {
                id: "if",
                title: "Only if",
                text: "if checks something. When it is true, Python does the lines under it that are pushed to the right. When it isn't, it skips them.\n\nDon't forget the : at the end. The editor pushes the next line for you.",
                shows: "if heat > 30:\n    print(\"Drink some water\")",
                task: "Ask for a temperature. If it is below 0, show: Ice! Otherwise show nothing.",
                start: "t = int(input(\"How many degrees? \"))\n",
                must: &["if"],
                typed: &["-5", "12", "0"],
                hints: ["Below is written <. So: if t < 0 and then a colon.", "The print goes on the next line, four spaces to the right."],
                answer: "t = int(input(\"How many degrees? \"))\nif t < 0:\n    print(\"Ice!\")\n",
                ..NONE
            },
            Step {
                id: "else",
                title: "If not, then",
                text: "else: takes care of all the other cases. It stands right under its if, not pushed to the right.",
                shows: "if age >= 18:\n    print(\"Come in\")\nelse:\n    print(\"Sorry\")",
                task: "Ask for a number. Show even or odd.",
                start: "n = int(input(\"A number? \"))\n",
                must: &["if", "else", "%"],
                typed: &["4", "7", "0"],
                hints: ["Even means: nothing is left over when you divide by 2.", "if n % 2 == 0: with two = signs, because one = puts something in a box."],
                answer: "n = int(input(\"A number? \"))\nif n % 2 == 0:\n    print(\"even\")\nelse:\n    print(\"odd\")\n",
                ..NONE
            },
            Step {
                id: "elif",
                title: "More than two ways",
                text: "elif means else if. Python looks from top to bottom and takes the first one that is true. The rest is skipped.",
                shows: "if n > 0:\n    print(\"plus\")\nelif n < 0:\n    print(\"minus\")\nelse:\n    print(\"zero\")",
                task: "Ask for the hour (0 to 23). Before 12 show: Good morning. Before 18 show: Good afternoon. Otherwise: Good evening",
                start: "hour = int(input(\"What hour is it? \"))\n",
                must: &["if", "elif", "else"],
                typed: &["8", "12", "17", "21"],
                hints: ["Start with the smallest: if hour < 12:", "Then elif hour < 18: and else: for the evening."],
                answer: "hour = int(input(\"What hour is it? \"))\nif hour < 12:\n    print(\"Good morning\")\nelif hour < 18:\n    print(\"Good afternoon\")\nelse:\n    print(\"Good evening\")\n",
                ..NONE
            },
            Step {
                id: "andor",
                title: "And, or, not",
                text: "Join questions together. With and, both must be true. With or, one is enough. not turns it around.",
                shows: "if sunny and warm:\n    print(\"Beach!\")",
                task: "A ride is for people from 10 to 60 years old, both included. Ask the age, then show yes or no.",
                start: "age = int(input(\"Your age? \"))\n",
                must: &["and|or|<= age <=", "if"],
                typed: &["9", "10", "35", "60", "61"],
                hints: ["\"10 or more\" is written >= 10.", "if age >= 10 and age <= 60:"],
                answer: "age = int(input(\"Your age? \"))\nif age >= 10 and age <= 60:\n    print(\"yes\")\nelse:\n    print(\"no\")\n",
                ..NONE
            },
            Step {
                id: "password",
                title: "Project: the secret word",
                text: "== asks whether two things are the same. With words, capitals count: \"Panda\" is not \"panda\".\n\nword.lower() gives the word in small letters.",
                shows: "if word.lower() == \"yes\":\n    print(\"Great\")",
                task: "The secret word is bamboo. Ask for it. Show Welcome if it is right, with capitals or without. Otherwise show: Go away",
                start: "secret = \"bamboo\"\nword = input(\"Secret word? \")\n",
                must: &["==|!=", "lower()"],
                typed: &["bamboo", "BamBoo", "apple"],
                hints: ["Compare word.lower() with secret.", "if word.lower() == secret: and then an else."],
                answer: "secret = \"bamboo\"\nword = input(\"Secret word? \")\nif word.lower() == secret:\n    print(\"Welcome\")\nelse:\n    print(\"Go away\")\n",
                ..NONE
            },
        ],
    },
    Chapter {
        title: "Again and again",
        project: false,
        steps: &[
            Step {
                id: "for",
                title: "Five times, please",
                text: "for repeats the lines under it. range(5) counts 0, 1, 2, 3, 4: five times, starting at zero.\n\nEach time, the next number is in the box i.",
                shows: "for i in range(3):\n    print(\"Knock\", i)",
                task: "Show the word Hurray 5 times, with one single print.",
                start: "",
                must: &["for", "range"],
                hints: ["The first line is for i in range(5) and then a colon.", "The print goes under it, pushed to the right."],
                answer: "for i in range(5):\n    print(\"Hurray\")\n",
                ..NONE
            },
            Step {
                id: "range2",
                title: "Count from, count to",
                text: "range(1, 6) starts at 1 and stops before 6. The end is never included: it is the question people trip over most.",
                shows: "for n in range(1, 4):\n    print(n)",
                task: "Show the table of 7, from 7 to 70, one number per line.",
                start: "for n in range(1, 5):\n    print(n)\n",
                must: &["for", "range"],
                hints: ["Count from 1 to 10. Where must range stop?", "range(1, 11), and show n * 7."],
                answer: "for n in range(1, 11):\n    print(n * 7)\n",
                ..NONE
            },
            Step {
                id: "sum",
                title: "Add them all up",
                text: "A very common trick: a box starts at 0 before the loop, and every turn adds something to it. After the loop, the total is in it.",
                shows: "total = 0\nfor n in range(1, 4):\n    total = total + n\nprint(total)",
                task: "Work out 1 + 2 + 3 and so on up to 100, and show only the total.",
                start: "total = 0\n",
                must: &["for|while", "total"],
                hints: ["It is the example, with another end.", "range(1, 101). And the print is not pushed to the right, or it shows every turn."],
                answer: "total = 0\nfor n in range(1, 101):\n    total = total + n\nprint(total)\n",
                ..NONE
            },
            Step {
                id: "while",
                title: "As long as",
                text: "while repeats as long as something is true. Something inside must change, or it never ends.\n\nIf that happens, press Stop. Nothing breaks.",
                shows: "n = 3\nwhile n > 0:\n    print(n)\n    n = n - 1",
                task: "Count down from 5 to 1 with while, then show: Liftoff!",
                start: "n = 5\n",
                must: &["while"],
                hints: ["Look at what the example does with n.", "The last print stands at the left edge, after the loop."],
                answer: "n = 5\nwhile n > 0:\n    print(n)\n    n = n - 1\nprint(\"Liftoff!\")\n",
                ..NONE
            },
            Step {
                id: "stairs",
                title: "Project: a staircase",
                text: "You can multiply words: \"#\" * 3 makes ###. With a loop, that draws.",
                shows: "print(\"=\" * 10)",
                task: "Draw a staircase of 5 steps with #: one on the first line, two on the second, up to five.",
                start: "",
                must: &["for|while", "*"],
                hints: ["On line n there are n signs. So count from 1 to 5.", "for n in range(1, 6): and then print(\"#\" * n)"],
                answer: "for n in range(1, 6):\n    print(\"#\" * n)\n",
                ..NONE
            },
        ],
    },
    Chapter {
        title: "Lists",
        project: false,
        steps: &[
            Step {
                id: "list",
                title: "Many things in one box",
                text: "A list keeps things in order, between square brackets. Each has a number, and the counting starts at 0.\n\nlen() says how many there are.",
                shows: "fruits = [\"apple\", \"kiwi\"]\nprint(fruits[0])\nprint(len(fruits))",
                task: "Show the third day of the list, then how many days there are.",
                start: "days = [\"Mon\", \"Tue\", \"Wed\", \"Thu\"]\n",
                must: &["days[", "len("],
                hints: ["The first is number 0, the second number 1. The third?", "print(days[2]) and then print(len(days))"],
                answer: "days = [\"Mon\", \"Tue\", \"Wed\", \"Thu\"]\nprint(days[2])\nprint(len(days))\n",
                ..NONE
            },
            Step {
                id: "append",
                title: "Add and look",
                text: "append puts something at the end of a list. in asks whether something is there.",
                shows: "bag = [\"map\"]\nbag.append(\"rope\")\nif \"rope\" in bag:\n    print(\"Let's climb\")",
                task: "Add milk to the list, then show the whole list with print.",
                start: "shopping = [\"bread\", \"eggs\"]\n",
                must: &["append"],
                hints: ["The name of the list, a dot, then append.", "shopping.append(\"milk\"), then print(shopping)."],
                answer: "shopping = [\"bread\", \"eggs\"]\nshopping.append(\"milk\")\nprint(shopping)\n",
                ..NONE
            },
            Step {
                id: "each",
                title: "One after the other",
                text: "for walks through a list without any counting. Each turn, the next thing is in the box.",
                shows: "for fruit in [\"apple\", \"kiwi\"]:\n    print(\"I eat a\", fruit)",
                task: "Say hello to each friend: Hello Ana, then Hello Ben, then Hello Zoe.",
                start: "friends = [\"Ana\", \"Ben\", \"Zoe\"]\n",
                must: &["for"],
                hints: ["for friend in friends and a colon.", "Under it, print the word Hello and the box friend."],
                answer: "friends = [\"Ana\", \"Ben\", \"Zoe\"]\nfor friend in friends:\n    print(\"Hello\", friend)\n",
                ..NONE
            },
            Step {
                id: "filter",
                title: "Only the good ones",
                text: "Put an if inside a for: the lines under the if are pushed twice to the right. That is how programs search.",
                shows: "for n in [3, 8, 5]:\n    if n > 4:\n        print(n)",
                task: "Show only the prices below 10, one per line.",
                start: "prices = [12, 5, 9, 30, 10, 2]\n",
                must: &["for", "if"],
                hints: ["Walk through the prices, and ask about each one.", "if price < 10: inside the for, and the print inside the if."],
                answer: "prices = [12, 5, 9, 30, 10, 2]\nfor price in prices:\n    if price < 10:\n        print(price)\n",
                ..NONE
            },
            Step {
                id: "highest",
                title: "Project: the best score",
                text: "Python has max() for this, but finding the biggest yourself teaches you to think like a programmer: remember the best so far, and replace it when you see a better one.",
                shows: "best = scores[0]   # so far",
                task: "Find the highest score with a loop, without max, and show it.",
                start: "scores = [41, 87, 63, 92, 58]\nbest = scores[0]\n",
                must: &["for", "if|max", "best"],
                hints: ["Look at each score. Is it more than best?", "Then it goes in the box: best = score. Show best after the loop."],
                answer: "scores = [41, 87, 63, 92, 58]\nbest = scores[0]\nfor score in scores:\n    if score > best:\n        best = score\nprint(best)\n",
                ..NONE
            },
        ],
    },
    Chapter {
        title: "Your own orders",
        project: false,
        steps: &[
            Step {
                id: "def",
                title: "Teach it a new word",
                text: "def makes an order of your own, called a function. The lines under it wait until you call it by its name, with brackets.",
                shows: "def greet():\n    print(\"Hi there\")\n\ngreet()\ngreet()",
                task: "Make a function called line that shows ten - signs. Call it, show Menu, then call it again.",
                start: "def line():\n    \n",
                must: &["def line", "line()"],
                hints: ["Inside: print(\"-\" * 10)", "After the function, at the left edge: line(), then the print of Menu, then line() again."],
                answer: "def line():\n    print(\"-\" * 10)\n\nline()\nprint(\"Menu\")\nline()\n",
                ..NONE
            },
            Step {
                id: "param",
                title: "Give it something",
                text: "Between the brackets you can hand something over. Inside the function it has the name you chose there.",
                shows: "def shout(word):\n    print(word.upper() + \"!\")\n\nshout(\"hello\")",
                task: "Make a function called hello that takes a name and shows: Hello Ana, how are you?",
                start: "def hello(name):\n    \n",
                must: &["def hello"],
                tries: "\nhello(\"Ana\")\nhello(\"Ben\")\n",
                hints: ["Use an f with a hole: {name}", "print(f\"Hello {name}, how are you?\"). You needn't call it, I will try it with two names."],
                answer: "def hello(name):\n    print(f\"Hello {name}, how are you?\")\n",
                ..NONE
            },
            Step {
                id: "return",
                title: "Get something back",
                text: "print only shows. return gives the result back to whoever called, so it can go in a box or in another sum.",
                shows: "def double(n):\n    return n * 2\n\nprint(double(4) + 1)",
                task: "Make a function called area that takes width and height and gives back the area.",
                start: "def area(width, height):\n    \n",
                must: &["def area", "return"],
                tries: "\nprint(area(3, 4))\nprint(area(10, 2) + 1)\n",
                hints: ["The area is width times height.", "One line is enough, starting with return."],
                answer: "def area(width, height):\n    return width * height\n",
                ..NONE
            },
            Step {
                id: "bigger",
                title: "Decide, then return",
                text: "return also ends the function at once. So you can answer early, and leave the rest for the other cases.",
                shows: "def sign(n):\n    if n < 0:\n        return \"minus\"\n    return \"plus\"",
                task: "Make a function called price that takes an age. Below 12 it gives back 5, otherwise 9.",
                start: "def price(age):\n    \n",
                must: &["def price", "return", "if"],
                tries: "\nprint(price(4))\nprint(price(12))\nprint(price(40))\n",
                hints: ["if age < 12: then return 5.", "After it, not pushed under the if: return 9."],
                answer: "def price(age):\n    if age < 12:\n        return 5\n    return 9\n",
                ..NONE
            },
            Step {
                id: "vowels",
                title: "Project: count the vowels",
                text: "A for can also walk through a word, letter by letter. Everything comes together here: a function, a loop, a question and a counter.",
                shows: "for letter in \"panda\":\n    print(letter)",
                task: "Make a function called vowels that takes a word and gives back how many of its letters are in aeiou.",
                start: "def vowels(word):\n    count = 0\n    \n",
                must: &["def vowels", "return", "for|sum"],
                tries: "\nprint(vowels(\"banana\"))\nprint(vowels(\"rhythm\"))\nprint(vowels(\"education\"))\n",
                hints: ["For each letter: if letter in \"aeiou\": add 1 to count.", "return count stands under the for, not inside it."],
                answer: "def vowels(word):\n    count = 0\n    for letter in word:\n        if letter in \"aeiou\":\n            count = count + 1\n    return count\n",
                ..NONE
            },
        ],
    },
    Chapter {
        title: "Real little programs",
        project: false,
        steps: &[
            Step {
                id: "dict",
                title: "Look it up",
                text: "A dictionary keeps pairs: a word, and what belongs to it. You ask with the word instead of a number.",
                shows: "ages = {\"Ana\": 12, \"Ben\": 9}\nprint(ages[\"Ben\"])\nages[\"Zoe\"] = 15",
                task: "Ask for a fruit and show its price. If it isn't in the dictionary, show: unknown",
                start: "prices = {\"apple\": 2, \"kiwi\": 1, \"mango\": 4}\nfruit = input(\"Which fruit? \")\n",
                must: &["prices[|get(", "in|get("],
                typed: &["kiwi", "mango", "stone"],
                hints: ["if fruit in prices: asks whether it is there.", "Then show prices[fruit], and unknown in the else."],
                answer: "prices = {\"apple\": 2, \"kiwi\": 1, \"mango\": 4}\nfruit = input(\"Which fruit? \")\nif fruit in prices:\n    print(prices[fruit])\nelse:\n    print(\"unknown\")\n",
                ..NONE
            },
            Step {
                id: "fizz",
                title: "The famous one",
                text: "FizzBuzz is asked in real job interviews. Count, but say Fizz for the numbers you can divide by 3, Buzz for 5, and FizzBuzz for both.",
                shows: "1, 2, Fizz, 4, Buzz, Fizz ...",
                task: "Do it from 1 to 15, one per line.",
                start: "for n in range(1, 16):\n    \n",
                must: &["for|while", "if", "%"],
                hints: ["Ask about both first. Otherwise 15 is already caught by Fizz.", "if n % 15 == 0, then elif for 3, elif for 5, and else shows n."],
                answer: "for n in range(1, 16):\n    if n % 15 == 0:\n        print(\"FizzBuzz\")\n    elif n % 3 == 0:\n        print(\"Fizz\")\n    elif n % 5 == 0:\n        print(\"Buzz\")\n    else:\n        print(n)\n",
                ..NONE
            },
            Step {
                id: "guess",
                title: "Guess my number",
                text: "A real game. The loop goes on until the guess is right, and each turn gives a clue.\n\nThe number is fixed here so I can check it. Later, import random and random.randint(1, 20) will surprise you.",
                shows: "while guess != number:\n    guess = int(input(\"Try: \"))",
                task: "Ask until the number is found. Show higher when the guess is too small, lower when it is too big, and Found! at the end.",
                start: "number = 13\nguess = 0\nwhile guess != number:\n    guess = int(input(\"Try: \"))\n",
                must: &["while", "if"],
                typed: &["5\n18\n13", "13"],
                hints: ["Inside the loop, after the input: if guess < number, show higher.", "elif guess > number shows lower. Found! comes after the loop, at the left edge."],
                answer: "number = 13\nguess = 0\nwhile guess != number:\n    guess = int(input(\"Try: \"))\n    if guess < number:\n        print(\"higher\")\n    elif guess > number:\n        print(\"lower\")\nprint(\"Found!\")\n",
                ..NONE
            },
            Step {
                id: "quiz",
                title: "A quiz with a score",
                text: "Questions and answers in a list of pairs. for can unpack both at once.",
                shows: "for question, answer in quiz:\n    print(question)",
                task: "Ask every question with input, count the right answers, then show the result like: 2 / 3",
                start: "quiz = [(\"2 + 2? \", \"4\"), (\"Capital of France? \", \"Paris\"), (\"5 * 3? \", \"15\")]\nscore = 0\n",
                must: &["for", "input", "score"],
                typed: &["4\nParis\n15", "4\nRome\n15", "1\n2\n3"],
                hints: ["In the loop: reply = input(question), then compare with answer.", "At the end: print(score, \"/\", len(quiz))"],
                answer: "quiz = [(\"2 + 2? \", \"4\"), (\"Capital of France? \", \"Paris\"), (\"5 * 3? \", \"15\")]\nscore = 0\nfor question, answer in quiz:\n    reply = input(question)\n    if reply == answer:\n        score = score + 1\nprint(score, \"/\", len(quiz))\n",
                ..NONE
            },
            Step {
                id: "words",
                title: "Count the words",
                text: "text.split() cuts a text into a list of words. With a dictionary you can count each one: this is how search engines began.\n\nAfter this you can write programs of your own. The projects are waiting for you.",
                shows: "counts = {}\ncounts[\"hi\"] = counts.get(\"hi\", 0) + 1",
                task: "Make a function called count_words that takes a text and gives back a dictionary with how often each word is there.",
                start: "def count_words(text):\n    counts = {}\n    \n",
                must: &["def count_words", "split", "return"],
                tries: "\nprint(sorted(count_words(\"a cat and a dog and a bird\").items()))\nprint(sorted(count_words(\"one\").items()))\n",
                hints: ["for word in text.split(): and in it, the second line of the example with word.", "counts[word] = counts.get(word, 0) + 1, then return counts after the loop."],
                answer: "def count_words(text):\n    counts = {}\n    for word in text.split():\n        counts[word] = counts.get(word, 0) + 1\n    return counts\n",
                ..NONE
            },
        ],
    },
    super::more::WORDS,
    super::more::ERRORS,
    super::more::LISTS,
    super::more::THINGS,
    super::more::HANGMAN,
    super::more::SECRETS,
    super::more::HUNT,
    super::more::NOUGHTS,
];

/// Every step in order, with its chapter.
pub fn all() -> impl Iterator<Item = (usize, &'static Step)> {
    CHAPTERS.iter().enumerate().flat_map(|(c, ch)| ch.steps.iter().map(move |s| (c, s)))
}

#[cfg(test)]
pub fn count() -> usize {
    CHAPTERS.iter().map(|c| c.steps.len()).sum()
}

/// What the program is missing: something the step is about.
pub fn missing(step: &Step, code: &str) -> Option<&'static str> {
    // (what only stands in a note doesn't count, except where the note is the point)
    let bare: String = if step.must.contains(&"#") { code.into() } else { code.lines().map(|l| super::editor::without_note(l)).collect::<Vec<_>>().join("\n") };
    let word = |w: &str| {
        let sides = w.chars().all(|c| c.is_alphabetic());
        bare.match_indices(w).any(|(i, _)| {
            let near = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            !sides || !near(bare[..i].chars().next_back()) && !near(bare[i + w.len()..].chars().next())
        })
    };
    step.must.iter().find(|m| !m.split('|').any(word)).map(|m| m.split('|').next().unwrap_or(m))
}

/// The same words, whatever the spaces at the ends of the lines.
pub fn same(a: &str, b: &str) -> bool {
    let n = |s: &str| s.trim_end().lines().map(|l| l.trim_end().to_string()).collect::<Vec<_>>();
    n(a) == n(b)
}
