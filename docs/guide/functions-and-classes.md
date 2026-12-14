# Language guide: functions, classes, objects and references

> ← [Language guide overview](../language-guide.md) | Previous: [operators, statements, control flow and loops](expressions-and-control.md) | Next: [errors, directives, hotkeys, cheat sheets and gaps](errors-directives-hotkeys.md)

## Functions

A function is a name, a list of parameters, and a body. In v2 it is a
definition at the top level of the script:

```ahk
; a function, called with and without parentheses
Greet(name) {
  return "hello, " name
}
FileAppend Greet("world"), "*"
FileAppend Greet("again"), "*"
```

```json
["hello, world","hello, again"]
```

The two calls are different. `Greet("world")` is the call of the name.
`Greet "again"`, with no parentheses, is a call statement whose parameter is
the text `"again"`. A bare `Greet` with nothing after it is the **function as
a value**, and v2 hands the function over instead of calling it:

```ahk
; a bare name in a value position is the function, not a call
Greet(name) {
  return "hello, " name
}
FileAppend " " Greet "again", "*"
```

```json
{"ok":false,"error":"Expected a String but got a Func.","error_line":5}
```

```ahk
; the name of a function is a value, and its Call method calls it
f := Abs
FileAppend f.Call(-3), "*"
```

```json
["3"]
```

### Parameters

| Form | Means |
|---|---|
| `a` | a required parameter |
| `a := 1` | a parameter with a default |
| `a?` | a parameter that may be left out, and has no value when it is |
| `rest*` | the rest of the arguments, as an array |
| `byref` | a parameter that holds a reference |
| `&target` | a parameter that is an alias of the variable of the caller |

```ahk
; a default and a rest parameter
Sum(a, b := 10, more*) {
  total := a + b
  for v in more
    total += v
  return total
}
FileAppend Sum(1) . " / " . Sum(1, 2) . " / " . Sum(1, 2, 3, 4), "*"
```

```json
["11 / 3 / 10"]
```

The number of the arguments is checked. A call that the script writes is
checked, and the failure names the function:

```json
{"ok":false,"error":"Too few parameters passed to function.\n     Specifically: Abs"}
```

A method is checked at the run and says it in other words: "Missing a
required parameter." for too few, and "Too many parameters passed to
function." for too many.

**v1:** the default of a parameter may be written with the equals sign too:
`f(a = 5)` and `f(a := 5)` are the same. The call is checked when the
script loads, and a name that is not a function is refused there with "Call
to nonexistent function.".

### By-reference parameters

A parameter written `&Left` is an alias of the variable of the caller:
reading it reads there, and writing it writes there. The caller passes a
reference, `&a`.

```ahk
; a by-reference swap
Swap(&Left, &Right) {
  t := Left
  Left := Right
  Right := t
}
a := 1
b := 2
Swap(&a, &b)
FileAppend a "," b, "*"
```

```json
["2,1"]
```

A built-in that writes back uses the same marker:

```ahk
; a built-in with by-reference outputs
SplitPath "C:\dir\file.txt", &name, &dir, &ext
FileAppend name "|" dir "|" ext, "*"
```

```json
["file.txt|C:\\dir|txt"]
```

A parameter that is not written that way holds the reference as a value of
its own, and reading it fails. See [References](#references).

**v1:** a by-reference parameter is written `ByRef name`, and the caller
passes the variable. The commands of the v1 write into a variable of the
caller through the **name** of the variable, not through a reference.

### Closures and lambdas

A lambda is an expression: `(a, b) => a + b` is a function with two
parameters and one expression as its body. A lambda may also be a block.

```ahk
; a lambda as a value
Twice := (x) => x * 2
FileAppend Twice(21), "*"
```

```json
["42"]
```

A function value is called through `Call`, or with the name of the variable
and parentheses:

```ahk
; a function value called through Call, and called by its name
Add := (a, b) => a + b
FileAppend Add.Call(2, 3) . " / " . Add(2, 3), "*"
```

```json
["5 / 5"]
```

**v1:** the name of a function is not a value. `x := StrLen` leaves `x`
blank, and the name of a command is not a value either.

### Where a definition goes

**v2:** functions are declared at the top level of the script, or as methods
of a class. The definition of a function does not have to come before its
call: the reader of the script finds it wherever it is.

```ahk
; the definition may come after the call
Outer() {
  return Inner()
}
Inner() {
  return 7
}
FileAppend Outer(), "*"
```

```json
["7"]
```

A definition inside another function is accepted too, and the inner name is
visible inside the outer body:

```ahk
; a definition inside a definition
F() {
  Inner() {
    return 1
  }
  return Inner()
}
FileAppend F(), "*"
```

```json
["1"]
```

**v1:** a function may be defined at the top level, and the reader of the
script finds it wherever it is, before or after the call. A v1 definition is
told apart from a call by the rest of the line -- see the section on
functions above.

## Classes and objects

### A class definition

A class is a name, an optional base, and a body of members.

```ahk
; a class with a constructor and a method
class Point {
  __New(x, y) {
    this.x := x
    this.y := y
  }
  Show() {
    return this.x "," this.y
  }
}
p := Point(3, 4)
FileAppend p.Show(), "*"
```

```json
["3,4"]
```

`__New` is the constructor, and it runs when the class is called. `this` is
the instance.

### The members

| Member | Written as |
|---|---|
| a method | `Name(a) { ... }` |
| a static method | `static Name(a) { ... }` |
| a property | `name { get => ..., set => ... }` |
| a static property | `static name := value` |
| an instance property | `name := value` |
| a nested class | `class Name { ... }` inside the body |

```ahk
; a property with a getter and a setter, and a static
class Counter {
  static Count := 0
  value {
    get => this._value
    set => this._value := value
  }
  static Bump() {
    Counter.Count += 1
  }
}
c := Counter()
c.value := 41
Counter.Bump()
FileAppend c.value " " Counter.Count, "*"
```

```json
["41 1"]
```

The body of a getter or a setter may be an expression after `=>` or a block
of statements between braces.

**v1:** there is no static method. `static Say() { ... }` is refused with
"Invalid class variable declaration." with the line under it. The v1 has the
`__Init` constructor, and `new C()` makes the instance.

**v1:** the body of the getter is a block of statements only, and an
expression after `=>` is refused with "Not a valid property getter/setter.".

**v2:** a duplicate name in the class body is refused, and the refusal names
the path of the member: "C.Prototype.Foo".
**v1:** the duplicate names the member that was written: "Duplicate
declaration." with "x".

### this, base and super

`this` is the object the method was called on. `super` reaches the member of
the base class.

```ahk
; super reaches the method of the base
class Base {
  Name() {
    return "base"
  }
}
class Child extends Base {
  Name() {
    return "child<" . super.Name() . ">"
  }
}
FileAppend Child().Name(), "*"
```

```json
["child<base>"]
```

`super` takes no parameters of its own, and `super.Name()` is the method of
the base. `super.Prop` and `super[key]` are the property and the item of the
base.

**v1:** the word is `base`, and `base.Method()` calls the method of the base
of the class where the method was defined.

```ahk
; v1: base is the word, and the braces go where the v1 puts them
class Base {
  Say() {
    return "base"
  }
}
class Child extends Base {
  Say() {
    return "child:" . base.Say()
  }
}
c := new Child()
FileAppend, % c.Say(), *
```

```json
["child:base"]
```

**v2:** the base of an object is the prototype of its class, and `super` is
the way to reach it.
**v1:** the base is the base of the class where the method was defined, and
the word `base` reaches it.

### The prototype and __Class

Every class has a `Prototype`, and an instance of the class has it in its
chain. The name of the class of a value is `__Class`.

```ahk
; the class of an instance, of a plain object, and of a class
class Thing {
}
t := Thing()
o := {a: 1}
FileAppend t.__Class . " " . o.__Class . " " . Thing.__Class, "*"
```

```json
["Thing Object Class"]
```

**v2:** every value carries `__Class`: `Integer`, `Float`, `String`, `Array`,
`Map`, `VarRef`, `Func`, the name of the class of the script. Writing it on
a value that is not an object is refused with "Property is read-only."; on an
object it is written like any other property and shadows the real class.

**v1:** only an object has `__Class`, and a plain object of the v1 has no
class, so its `__Class` is empty.

### new

**v2:** there is no `new`. The class is called: `Point(3, 4)` makes an
instance.
**v1:** `new` makes the instance: `p := new Point(3, 4)`. The word is not
reserved, so `new := 5` is a variable of the script.

**v1:** the class of the v1 is a variable: `new` reads the variable, and a
class name that the script assigned something else makes nothing.

**v2:** the name of a class may not be an output variable: `Thing := 5` is
refused with "This Class cannot be used as an output variable."

### Plain objects

An object literal `{a: 1, b: 2}` makes a plain object with the properties
named.

```ahk
; an object literal, read and written
o := {a: 1, b: 2}
o.c := 3
FileAppend o.a "," o.b "," o.c, "*"
```

```json
["1,2,3"]
```

```ahk
; the base object has HasProp, HasOwnProp and the rest
o := {a: 1}
FileAppend o.HasProp("a") "," o.HasProp("z"), "*"
```

```json
["1,0"]
```

**v2:** the item `o["a"]` of a plain object is not its property: the v2 asks
the `__Item` of the object, and a plain object has none. `o["a"]` fails with
"This value of type \"Object\" has no property named \"__Item\".".
**v1:** the item of an object is the property of that name. `o["b"]` reads
the property `b`, `o["B"]` reads it too, and `o["b"] := 5` writes it.

**v2:** a member that is not there is refused, and the refusal names the type
and the member: "This value of type \"Integer\" has no property named
\"nothing\".".
**v1:** a member that is not there answers an empty text, and so does the
member of a value that is not an object.

**v2:** a property name in an object literal must be a name, and a computed
name is written `{%x%: 1}`.
**v1:** the name of a property may be any text, and a computed name is
refused with "Quote marks are required around this key.".

## The class types of the runtime

The runtime carries classes the script cannot extend. They are classes:
their instance is an object, their methods are methods, and their `__Class`
is their name.

| Class | What it is |
|---|---|
| `Object` | the root of the chain of the classes |
| `Array` | an array, `[1, 2, 3]` |
| `Map` | a map, `Map("a", 1)` |
| `Buffer` | a block of bytes |
| `File` | an open file |
| `Func` | a function, a method or a lambda |
| `Gui`, `Menu`, `Hotkey` | the desktop objects |
| `Enumerator` | the walker of a loop |
| `ClipboardAll` | the state of the clipboard |
| `Error` and the error classes | the failures |

The members of each are in `docs/ahk-v2-reference.md`, under "The methods of
the class types".

### Arrays

An array is `[1, 2, 3]`. Positions count from one. `Length` is the number of
places, `Push` adds at the end, `InsertAt` and `RemoveAt` insert and remove.

```ahk
; an array counts from one
a := [1, 2, 3]
a.Push(4)
FileAppend a[1] "," a[4] "," a.Length, "*"
```

```json
["1,4,4"]
```

**v2:** an index that is not there is refused with "Invalid index.", and so
is a write to one.

```ahk
; v2: an array does not grow with the write of a missing place
a := [1, 2]
a[5] := 7
```

```json
{"ok":false,"error":"Invalid index.","error_line":3}
```

**v1:** the array of the v1 is an object, and `a.Length()` is a **method**,
not a property: `a.Length` is an empty text. The v1 has `Insert` and
`Remove`, where the v2 has `InsertAt` and `RemoveAt`. A place that is not
there reads as the empty text, and writing it makes the array grow:

```ahk
; v1: the write of a missing place grows the array
a := [1, 2]
a[5] := 7
FileAppend, % a[5] "|" a.Length(), *
```

```json
["7|5"]
```

```ahk
; v1: the length is a method, and the names of the insert and the remove differ
a := ["x", "y"]
a.Insert("z")
FileAppend, % a.Length() "|" a[3], *
```

```json
["3|z"]
```

### Maps

A map is `Map(key, value, ...)`. A key that is not there is refused with
"Item has no value.".

```ahk
; a map, written and read
m := Map("x", 1)
m["y"] := 2
FileAppend m["x"] "," m["y"] "," m.Count, "*"
```

```json
["1,2,2"]
```

There is no map class in the v1. An object of the v1 serves the purpose, and
its item is its property.

## References

A reference is a value of its own kind, and a v2 names it a `VarRef`. It
points at a variable by its name and by its scope. It is not a text and not
a number; it is an object, so `IsObject` of a reference is one.

A reference is written `&name`, and a built-in that wants a variable takes
one:

```ahk
; IsSetRef wants a reference, not the value
x := 1
a := IsSetRef(&x)
b := IsSetRef(&nothere)
FileAppend a "," b, "*"
```

```json
["1,0"]
```

`IsSet` is carried by this runtime: it asks whether the name it is given
has a value.

The reference of a built-in variable, of a function and of a class is
refused. The reference is a value, so `IsObject(&x)` is 1, and an operation
that wants a text or a number says that it got a `VarRef`.

**v1:** a reference is not a value. A command that wants a variable takes
the **name** of the variable as a position, and the v1 function that wants
one says so in its table.

---

← [Language guide overview](../language-guide.md) | Previous: [operators, statements, control flow and loops](expressions-and-control.md) | Next: [errors, directives, hotkeys, cheat sheets and gaps](errors-directives-hotkeys.md)
