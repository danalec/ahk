# Rastreamento de Paridade — AutoHotkey v2.0.34 e v2.1-alpha.40

> Documento vivo de acompanhamento por dialeto, validado diretamente contra os executáveis oficiais via `ahk-mcp` e coberto pelo registro contínuo em [`crates/ahk/reference/audit/`](../../crates/ahk/reference/audit/) (`scripts/bug-hunt/audit_registry.py`) e pelos testes de regressão em [`crates/ahk/tests/v21_matrix.rs`](../../crates/ahk/tests/v21_matrix.rs).

Cada seção abaixo mantém o histórico específico do respectivo dialeto sem misturar regras ou comportamentos entre versões.

---

## Fechamento Atual — 6 Dialetos + Tracks 1–5 (Release 0.9.4 / v2.0.34)

### Tracks 1–5 (`v2.0.34` e `v2.1-alpha.40`) e estabilização desktop

- **Base `v2.0.34` & `v2.1-alpha.40` (Tracks 1–5):** paridade de `VarRef`/`PropRef`, `Struct`/`Struct.Array`/`Struct.Ptr`, motor PCRE completo em `RegExMatch`/`RegExReplace`, controles/menus/GUI (`Gui`, `Menu`, `Control*`), `HotIf`, `InputHook`, `A_KeybdHookInstalled`/`A_MouseHookInstalled`, `DllCall`/`ComCall`/`CallbackCreate` (trampolines nativos e retorno de structs), threads cooperativas (`Critical`, `Thread "Priority"|"Interrupt"|"NoTimers"`) e validação em janela real com **Quick Picto Viewer** e **`tapkey.ahk`**.
- **Extensões (`ks`, `h2`, `h1`):** auditorias completas executadas em ordem `ks -> h2 -> h1`, com regressões cobertas em `crates/ahk/tests/`.

### Resumo Global do Registro de Auditoria (`audit_registry.py summary`)

| Dialect | Total | Verified | Host-Only | Stale | Bug | Unreviewed |
|---|---:|---:|---:|---:|---:|---:|
| `v1` | 474 | 456 | 18 | 0 | 0 | 0 |
| `v2` | 802 | 766 | 36 | 0 | 0 | 0 |
| `v2.1` | 836 | 800 | 36 | 0 | 0 | 0 |
| `h1` | 110 | 109 | 1 | 0 | 0 | 0 |
| `h2` | 121 | 118 | 3 | 0 | 0 | 0 |
| `ks` | 137 | 136 | 1 | 0 | 0 | 0 |
| **ALL** | **2480** | **2385** | **95** | **0** | **0** | **0** |

---

## 1. AutoHotkey v2.1-alpha.40 (`--dialect=v2.1`) — Histórico inicial

### Rodada 1 — Paridade estrutural e de reflexão v2.1 (commit `c2afe6a2c`)

| Item | Sintoma anterior | Correção aplicada | Estado |
|---|---|---|---|
| `VarRef.Prototype.__Value` | `(&x).__Value` e `HasProp(&x, "__Value")` falhavam em v2.1 | Leitura/escrita via `r.__Value`, `UnsetError` (`"No value was returned."`) para variável unset, e reflexão `HasProp` em `Value::Reference` isolada da v2.0 | Corrigido e testado (`var_ref_value_property_matches_v21_and_is_absent_in_v20`) |
| `Struct.Array` / `Int32.Array()` / aridade | `Int32.Array()` falhava; `Int32.Array(3)`, `Struct.Array(Int32)` e `Int32[3](1)` não validavam aridade | `Int32.Array()` / `Struct.Array()` retornam `"Struct.Array"`; leitura `<Struct>.Array` retorna a classe `Struct.Array`; aridade incorreta falha com `"Invalid number of parameters."` (preservando `Struct.Array(Int32, 2)()` e `Int32[3]()`) | Corrigido e testado (`struct_array_calling_and_arity_match_v21`) |
| Reflexão de protótipos e estáticos v2.1 | Faltavam em `HasProp`/`HasOwnProp`/`GetMethod`: `Error.Show`, `Gui.{FontHandle, OnMessage}`, `Gui.Control.OnMessage`, `Gui.{Edit, ComboBox}.SetCue`, `Object.__Ref`, `Module.__Ref`, `PropRef.__Value`, `Struct.Prototype.{Ptr, Size, __New, __Ref}`, `Int32.Prototype.__Value`, `Struct.{At, Array, Ptr, __Item}`, além de invocação de `Struct.At` | Tabelas de protótipo/classe estáticas atualizadas atrás do gate `v2.1` + `struct_at_method_reference` / `call_a_method_reference` | Corrigido e testado (`prototype_and_class_static_reflection_matches_v21_and_v20`) |
| Estáticos específicos v2.1 de protótipos | `Any.Prototype.Props` e `ComValueRef.Prototype.__Value` ausentes em `ObjOwnProps(...)` | Incluídos no gate `v2.1` de `the_own_properties_of_a_prototype` e reflexão de primitivos | Corrigido e testado (`primitive_methods_and_base_property_match_v20_and_v21`, `class_hierarchy_own_props_and_prototype_obj_own_props_match_v20_and_v21`) |
| Aridade opcional de built-ins no v2.1 | `RunWait.IsByRef(4)` retornava `1` e `ControlGetPos.IsOptional(1)` / `PixelSearch.IsOptional(2)` não refletiam parâmetros opcionais iniciais do v2.1 | Metadados `PARAMETERS` diferenciados via `v2_1` em `builtin_param_flags` | Corrigido e testado (`builtin_func_byref_optional_and_boundfunc_variadic_match_v20_and_v21`) |

---

## 2. AutoHotkey v2.0.34 (`--dialect=v2`)

*(Todas as correções desta seção preservam integralmente o dialeto v2.1-alpha.40 e melhoram a conformidade comum de base v2.)*

| Item | Sintoma anterior | Correção aplicada | Estado |
|---|---|---|---|
| `ComValueRef` (`ComValueRef extends ComValue`) | `ComValue(0x4003, ptr)` / `ComValueRef(0x4003, ptr)`, `cv[]` e `cv.__Value` não existiam como subclasse tipada | Classe `ComValueRef` com `VT_BYREF` (`0x4000`), propriedades `Ptr`/`__Value`, indexação `cv[]` e `Type(cv) == "ComValueRef"` | Corrigido e testado (`com_value_ref_works_in_v2_and_v21`) |
| `OSError.Prototype.__New` | `OSError.Prototype.HasOwnProp("__New")` retornava `0` | Adicionado `__New` às tabelas de `oserror` em `classes/mod.rs` | Corrigido e testado (`prototype_and_class_static_reflection_matches_v21_and_v20`) |
| Métodos de `Any.Prototype` e `.base` em primitivos e `VarRef` | `(1).HasProp`, `(1).HasBase`, `("a").HasMethod`, `(1).GetMethod("HasProp")` e `(1).base.__Class` lançavam `MethodError` / `PropertyError` | Generalizado `the_base_method`, `builtins::{has_prop, has_method, has_base, get_method}` e leitura de `.base` em `read_property_fully` para `Integer`, `Float`, `String` e `VarRef` | Corrigido e testado (`primitive_methods_and_base_property_match_v20_and_v21`) |
| Hierarquia de herança de classes nativas | `ClipboardAll`, `BoundFunc`, `MenuBar`, `ComObject`, `ComValue` e `VarRef` tinham base incorreta | Ajustado em `classes::the_base_of`: `ClipboardAll -> Buffer`, `BoundFunc -> Func`, `MenuBar -> Menu`, `ComObject -> ComValue`, `ComValue -> Any`, `VarRef -> Any` | Corrigido e testado (`class_hierarchy_own_props_and_prototype_obj_own_props_match_v20_and_v21`) |
| Propriedades próprias de classes e protótipos | `Number`/`Integer`/`Float`/`String`/`MenuBar` omitiam `Call`; `ComValueRef` expunha `Call` próprio; `ComObjArray.Prototype` e `ComValueRef.Prototype` repetiam `Ptr` herdado | Atualizados `THE_CLASSES_THAT_OWN_THE_CALL` e `PROTOTYPE_MEMBERS` (`comvalue` com `Ptr`, `comvalueref` só com `__Item` na v2.0, `comobjarray` sem `Ptr`, `any` com seus membros) | Corrigido e testado (`class_hierarchy_own_props_and_prototype_obj_own_props_match_v20_and_v21`) |
| `ObjOwnProps(proto)` em protótipos sem método `.OwnProps()` | `ObjOwnProps(Any.Prototype)`, `ComValue.Prototype`, `ComValueRef.Prototype`, `ComObject.Prototype` e `VarRef.Prototype` falhavam com `MethodError` | `Runtime::own_method` enumera `the_own_properties_of_a_prototype` diretamente em protótipos enquanto chamadas diretas `Any.Prototype.OwnProps()` seguem lançando `MethodError` | Corrigido e testado (`class_hierarchy_own_props_and_prototype_obj_own_props_match_v20_and_v21`) |
| `Func.IsByRef` / `Func.IsOptional` e `BoundFunc.IsVariadic` | `RegExMatch.IsByRef(3)` e `RegExMatch.IsOptional(3)` retornavam `0` em built-ins; `StrLen.Bind("abc").IsVariadic` retornava `0` | Populado `PARAMETERS` via `builtin_param_flags` em `builtin_value` e definido `isvariadic = 1` em `bound_function` para v2/v2.1 | Corrigido e testado (`builtin_func_byref_optional_and_boundfunc_variadic_match_v20_and_v21`) |
| Mensagem de erro ao chamar método de instância em `Prototype` (`Map.Prototype.Clone()`) | `Map.Prototype.Clone()` caía em `Type mismatch.` em vez de `Expected a Map but got a Prototype.` | Restrito o desvio de método de base em `the_class_has_the_method` para a classe `"object"` apenas | Corrigido e testado (`class_hierarchy_own_props_and_prototype_obj_own_props_match_v20_and_v21`) |

---

## 3. AutoHotkey v1.1.37.02 (`--dialect=v1`)

| Item | Sintoma anterior em `--dialect=v1` | Correção aplicada (atrás do gate v1) | Estado |
|---|---|---|---|
| Chamada dinâmica `%fn%(...)` / `%bf%(...)` | Falhava com `"Expected a String or VarRef but got a Func."` / `BoundFunc` | Habilitado o atalho de chamada dinâmica de valor em `the_call_of_a_dynamic_name` para qualquer dialeto `is_the_v1()` | Corrigido e testado (`v1_object_methods_dynamic_func_calls_and_distinct_int_str_keys`) |
| `o.Delete(key)` / `o.Remove(key)` em objetos associativos v1 | Retornava `""` e não removia a chave | Adicionado suporte em `the_method_of_the_v1` + `the_delete_of_the_v1` preservando distinção entre chave inteira literal e string | Corrigido e testado (`v1_object_methods_dynamic_func_calls_and_distinct_int_str_keys`) |
| `a.Delete(first, last)` (2 argumentos) | Falhava com `"Too many parameters passed to function."` | Ajustada aridade máxima `2` em `call_method_of_a_value` (v1 array) e remoção de faixa em `array.rs` retornando quantidade removida | Corrigido e testado (`v1_object_methods_dynamic_func_calls_and_distinct_int_str_keys`) |
| `o.Clone()` em objetos v1 | Clone retornava vazio | Adicionado `"clone"` em `the_method_of_the_v1` chamando `clone_of_an_object` | Corrigido e testado (`v1_object_methods_dynamic_func_calls_and_distinct_int_str_keys`) |
| Chave inteira `1` vs string `"1"` em objetos v1 | Colapsava `1` e `"1"` na mesma chave (`Count() == 1`) | Prefixo interno `"\u{2}int:"` para chaves inteiras em `ObjectLiteral`, `the_keys_of_an_index`, `set_item`, `read_item`, `HasKey`, `Delete` e enumeração `for k, v` | Corrigido e testado (`v1_object_methods_dynamic_func_calls_and_distinct_int_str_keys`) |
| `o.SetCapacity(...)`, `o.GetCapacity(...)` e `o.GetAddress(key)` | `GetCapacity()` retornava `0` e `GetAddress()` retornava vazio para buffers de chave | Implementados em `the_method_of_the_v1` com buffers alocados (`\u{1}v1_key_buf:` / `\u{1}v1_cap`) ocultos de `Count()` e `for` | Corrigido e testado (`v1_object_methods_dynamic_func_calls_and_distinct_int_str_keys`) |
