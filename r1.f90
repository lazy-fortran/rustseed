! R1: translates to A2 the part of Rust in which r2.rs is written. Written in the Fortran of F0, on top of first_stage.f90.
!
! In this Rust there are usize, i64, u8 and bool, constants, functions with single values as results, let, if, while, for over a
! range, match with numbers, break, continue, return, = += -= and all operators but | and ^. The value of a function can stand at
! its end without return. There is one struct, whose fields are single values and arrays, and one variable of it, in main. All
! other functions get it as a reference, so its fields are the global variables of the program and nothing has to be passed.
! A text b"..." is an argument of type &[u8]. A name inside a function has one meaning at a time. Everything else is rejected.
!
! Numbers have 64 bits and no type of their own here. That usize, i64 and u8 agree, and the rules for references, are left to rustc,
! which translates the same source as a test. Every index, every division and every shift is checked while the program runs.
!
! Arguments are pushed from left to right. A text is pushed as its address, then its length.
program r1
  use first_stage
  implicit none

  ! The words of the language, then the names that mean something, in the order of enter_words
  integer, parameter :: w_mod = 1, w_use = 2, w_const = 3, w_struct = 4, w_fn = 5, w_let = 6, w_if = 7, w_while = 8, w_for = 9
  integer, parameter :: w_match = 10, w_break = 11, w_continue = 12, w_return = 13, w_else = 14, w_mut = 15, w_in = 16, w_as = 17
  integer, parameter :: w_true = 18, w_false = 19, w_otherwise = 20, w_usize = 21, w_i64 = 22, w_u8 = 23, w_bool = 24
  integer, parameter :: w_b = 25, w_len = 26, w_get_byte = 27, w_put_byte = 28, w_put_error_byte = 29, w_stop = 30

  integer, parameter :: t_none = 0, t_number = 1, t_bool = 2, t_text = 3, t_struct = 4

  ! The present expression: in memory at the register x_base + x_distance, or for x_base = x_value in t0. The length of a text: t1
  integer, parameter :: x_value = -1
  integer :: x_type, x_base, x_distance

  ! What a name means outside of functions
  integer, parameter :: c_constant = 1, c_function = 2
  integer :: class(name_limit)                   ! 0 for an unknown name
  integer :: type(name_limit)                    ! of the result
  integer :: place(name_limit)                   ! value of a constant, or the token behind the name of a function
  integer :: signature_of(name_limit)

  ! As a field of the struct
  integer :: struct_name, fields                 ! 0 as long as there is none
  integer :: field_type(name_limit)              ! t_none: no field
  integer :: field_place(name_limit)             ! distance from t6
  integer :: field_size(name_limit)              ! elements of an array, 0 for a single value
  logical :: has_variable

  ! In the present function
  integer :: local_place(name_limit)             ! distance from t7, 0 for an unknown name
  integer :: local_type(name_limit)
  integer :: locals, local_name(name_limit)

  integer :: globals, frame, result_type, i
  integer :: break_label, continue_label         ! 0 outside of loops

  call begin()
  call enter_words('mod use const struct fn let if while for match break continue return else mut in as true false _ ')
  call enter_words('usize i64 u8 bool b len get_byte put_byte put_error_byte stop ')
  call read_tokens()
  do i = 1, names
    class(i) = 0
    field_type(i) = t_none
    local_place(i) = 0
  end do
  locals = 0
  struct_name = 0
  fields = 0
  has_variable = .false.
  globals = 512                                  ! table of operations and memory of the runtime
  call new_function(w_get_byte, 1, t_number)
  call new_function(w_put_byte, 5 + t_number, t_none)
  call new_function(w_put_error_byte, 5 + t_number, t_none)
  call new_function(w_stop, 5 + t_number, t_none)
  call go_to(1)
  do while (kind /= k_end)
    call declaration()
  end do
  call out_line('jump memory')
  call out_line(':start')
  call out_line('call f_main')
  call out_line('set t0 0')
  call out_line('load64 t1 t6 0')
  call out_line('load64 t1 t1 20')
  call out_line('call_address t1')
  do i = 1, names                                ! now all functions are known
    if (class(i) == c_function .and. place(i) /= 0) call function_body(i)
  end do
  call out_end(globals)

contains

  ! ====== Tokens ======

  subroutine character_in_quotes(c)
    integer, intent(out) :: c
    c = source(at)
    if (c < 0 .or. c == line_end) call error('quote missing')
    at = at + 1
    if (c /= ichar('\')) return
    c = source(at)
    at = at + 1
    if (c == ichar('n')) then
      c = line_end
    else if (c /= ichar('\') .and. c /= quote .and. c /= ichar('"')) then
      call error('unknown character')
    end if
  end subroutine character_in_quotes

  subroutine read_character()
    integer :: c
    at = at + 1
    call character_in_quotes(c)
    if (source(at) /= quote) call error('quote missing')
    at = at + 1
    call add_token(k_number, c)
  end subroutine read_character

  subroutine read_text()                         ! its characters without \ replace it in the source
    integer :: first, last, c, name
    at = at + 1
    first = at
    last = at - 1
    do while (source(at) /= ichar('"'))
      call character_in_quotes(c)
      last = last + 1
      source(last) = c
    end do
    at = at + 1
    call keep(first, last, name)
    call add_token(k_text, name)
  end subroutine read_text

  subroutine read_tokens()
    integer :: c
    call read_source()
    c = source(at)
    do while (c >= 0)
      if (c == ichar(' ')) then
        at = at + 1
      else if (c == line_end) then
        line = line + 1
        at = at + 1
      else if (is_digit(c)) then
        call read_number()
      else if (c == ichar('b') .and. source(at + 1) == quote) then
        at = at + 1
        call read_character()
      else if (c == ichar('b') .and. source(at + 1) == ichar('"')) then
        at = at + 1
        call read_text()
      else if (is_letter(c)) then
        call read_name()
      else if (c == ichar('/') .and. source(at + 1) == ichar('/')) then
        call skip_line()
      else
        call read_symbol('== != <= >= += -= && || << >> -> => :: .. ')
      end if
      c = source(at)
    end do
    call add_token(k_end, 0)
  end subroutine read_tokens

  subroutine take_name(name)                     ! a name that is no word of the language
    integer, intent(out) :: name
    if (kind /= k_name .or. value < w_b) call error('name expected')
    name = value
    call next_token()
  end subroutine take_name

  ! ====== Expressions ======

  subroutine memory(s, its_base, its_distance)   ! an instruction with an address
    character(len=*), intent(in) :: s
    integer, intent(in) :: its_base, its_distance
    call out(s)
    call out_hex(its_base)
    call out_signed(' ', its_distance)
  end subroutine memory

  subroutine set_value(its_type)                 ! the expression is what stands in t0
    integer, intent(in) :: its_type
    x_type = its_type
    x_base = x_value
  end subroutine set_value

  subroutine set_place(its_type, its_base, its_distance)
    integer, intent(in) :: its_type, its_base, its_distance
    x_type = its_type
    x_base = its_base
    x_distance = its_distance
  end subroutine set_place

  subroutine to_value(wanted)                    ! of this type
    integer, intent(in) :: wanted
    if (x_type /= wanted) call error('wrong type')
    if (x_base /= x_value) call memory('load64 t0 t', x_base, x_distance)
    x_base = x_value
  end subroutine to_value

  recursive subroutine expression(wanted)
    integer, intent(in) :: wanted
    call binary(1)
    call to_value(wanted)
  end subroutine expression

  recursive subroutine index_expression()        ! [index]
    call expect('[')
    call expression(t_number)
    call expect(']')
  end subroutine index_expression

  recursive subroutine field()                   ! .name or .name[index] behind the struct
    integer :: name
    call expect('.')
    call take_name(name)
    if (field_type(name) == t_none) call error('unknown field')
    if (field_size(name) == 0) then
      call set_place(field_type(name), 6, field_place(name))
    else
      call index_expression()
      call out_number('set t1 ', field_size(name))
      call out_check('jump_outside t0 t1 c')
      call out_line('set t1 3')
      call out_line('shift_left t0 t1')
      call out_line('add t0 t6')
      call set_place(field_type(name), 0, field_place(name))
    end if
  end subroutine field

  recursive subroutine text(its_place)           ! the text itself, .len() or one byte of it
    integer, intent(in) :: its_place
    call memory('load64 t1 t', 7, its_place - 8)
    call take('.')
    if (taken) then
      call expect_word(w_len)
      call expect('(')
      call expect(')')
      call out_line('copy t0 t1')
      call set_value(t_number)
    else if (is('[')) then
      call index_expression()
      call memory('load64 t1 t', 7, its_place - 8)
      call out_check('jump_outside t0 t1 c')
      call memory('load64 t1 t', 7, its_place)
      call out_line('add t0 t1')
      call out_line('load8 t0 t0 0')
      call set_value(t_number)
    else
      call memory('load64 t0 t', 7, its_place)
      call set_value(t_text)
    end if
  end subroutine text

  recursive subroutine arguments(name)           ! of a call
    integer, intent(in) :: name
    integer :: signature, bytes
    signature = 1                                ! five times the one before, plus the type of the argument
    bytes = 0
    call expect('(')
    call take(')')
    do while (.not. taken)
      if (signature > 400000000) call error('too many arguments')
      call binary(1)
      if (x_type == t_none) call error('value expected')
      signature = 5*signature + x_type
      if (x_type /= t_struct) then
        call to_value(x_type)
        call out_line('push t0')
        bytes = bytes + 8
      end if
      if (x_type == t_text) then
        call out_line('push t1')
        bytes = bytes + 8
      end if
      if (.not. is(')')) call expect(',')
      call take(')')
    end do
    if (local_place(name) /= 0 .or. class(name) /= c_function) call error('no function')
    if (signature /= signature_of(name)) call error('wrong arguments')
    call out_name('call f_', name)
    call out_number('drop ', bytes)
    call set_value(type(name))
  end subroutine arguments

  recursive subroutine named(name)
    integer, intent(in) :: name
    if (is('(')) then
      call arguments(name)
    else if (local_place(name) /= 0) then
      call set_place(local_type(name), 7, local_place(name))
      if (x_type == t_text) call text(local_place(name))
      if (x_type == t_struct .and. is('.')) call field()
    else if (class(name) == c_constant) then
      call out_number('set t0 ', place(name))
      call set_value(t_number)
    else
      call error('unknown name')
    end if
  end subroutine named

  recursive subroutine primary()
    integer :: name
    if (kind == k_number) then
      call out_number('set t0 ', value)
      call set_value(t_number)
      call next_token()
    else if (kind == k_text) then
      call out_text(value, '')
      call set_value(t_text)
      call next_token()
    else if (is_word(w_true) .or. is_word(w_false)) then
      call out_number('set t0 ', w_false - value)
      call set_value(t_bool)
      call next_token()
    else if (is('(')) then
      call next_token()
      call binary(1)
      call expect(')')
    else if (is('&')) then
      call next_token()
      call take_word(w_mut)
      call primary()
      if (x_type /= t_struct) call error('a reference to something else than the struct')
    else
      call take_name(name)
      call named(name)
    end if
  end subroutine primary

  recursive subroutine unary()
    if (is('!')) then
      call next_token()
      call unary()
      call to_value(t_bool)
      call out_zero()
    else if (is('-')) then
      call next_token()
      call unary()
      call to_value(t_number)
      call out_line('copy t1 t0')
      call out_line('set t0 0')
      call out_line('subtract t0 t1')
    else
      call primary()
    end if
    call take_word(w_as)
    do while (taken)
      call to_value(t_number)
      if (is_word(w_u8)) then
        call out_line('set t1 ff')
        call out_line('and t0 t1')
      else if (.not. is_word(w_usize) .and. .not. is_word(w_i64)) then
        call error('unknown type')
      end if
      call next_token()
      call take_word(w_as)
    end do
  end subroutine unary

  pure function level() result(r)                ! of the operator that stands here, 0 if there is none
    integer :: r
    r = 0
    if (is('||')) r = 1
    if (is('&&')) r = 2
    if (is('==') .or. is('!=')) r = 3
    if (is('<') .or. is('>') .or. is('<=') .or. is('>=')) r = 3
    if (is('&')) r = 4
    if (is('<<') .or. is('>>')) r = 5
    if (is('+') .or. is('-')) r = 6
    if (is('*') .or. is('/') .or. is('%')) r = 7
  end function level

  recursive subroutine binary(least)             ! operators of this level and higher ones
    integer, intent(in) :: least
    integer :: operator, present, label
    call unary()
    present = level()
    do while (present >= least)
      operator = kind
      call next_token()
      if (present <= 2) then                     ! && and ||: the right side only if the left one does not decide
        call to_value(t_bool)
        call new_label(label)
        if (present == 1) call out('jump_is_not')
        if (present == 2) call out('jump_is')
        call out_number(' t0 0 l', label)
        call binary(present + 1)
        call to_value(t_bool)
        call out_number(':l', label)
      else
        call to_value(t_number)
        call out_line('push t0')
        call binary(present + 1)
        call to_value(t_number)
        call out_line('copy t1 t0')
        call out_line('pop t0')
        call out_operator(operator)
        if (present == 3) x_type = t_bool
      end if
      present = level()
      if (present == 0) return
    end do
  end subroutine binary

  ! ====== Statements ======

  subroutine new_local(name, its_place, its_type)
    integer, intent(in) :: name, its_place, its_type
    if (local_place(name) /= 0) call error('name used twice')
    local_place(name) = its_place
    local_type(name) = its_type
    locals = locals + 1
    local_name(locals) = name
  end subroutine new_local

  subroutine leave_scope(count)                  ! only the first names of the function stay known
    integer, intent(in) :: count
    do while (locals > count)
      local_place(local_name(locals)) = 0
      locals = locals - 1
    end do
  end subroutine leave_scope

  subroutine new_copy(its_place)                 ! of t0 in the frame
    integer, intent(out) :: its_place
    frame = frame + 8
    its_place = -frame
    call memory('store64 t0 t', 7, its_place)
  end subroutine new_copy

  subroutine zero()                              ! the memory for variables contains nothing else
    if (.not. is_word(w_false) .and. (kind /= k_number .or. value /= 0)) call error('0 or false expected')
    call next_token()
  end subroutine zero

  subroutine struct_value()                      ! NAME { field: 0, field: [0; SIZE] ... }
    integer :: name, count, elements
    if (has_variable) call error('only one variable of the struct')
    has_variable = .true.
    count = 0
    call next_token()
    call expect('{')
    call take('}')
    do while (.not. taken)
      call take_name(name)
      if (field_type(name) == t_none) call error('unknown field')
      count = count + 1
      call expect(':')
      elements = 0
      call take('[')
      if (taken) then
        call zero()
        call expect(';')
        call constant(elements)
        call expect(']')
      else
        call zero()
      end if
      if (elements /= field_size(name)) call error('wrong length')
      if (.not. is('}')) call expect(',')
      call take('}')
    end do
    if (count /= fields) call error('a field is missing')
  end subroutine struct_value

  subroutine let_statement()                     ! let mut name = value
    integer :: name, its_place
    call take_word(w_mut)
    call take_name(name)
    call expect('=')
    if (struct_name /= 0 .and. is_word(struct_name)) then
      call struct_value()
      call new_local(name, 8, t_struct)
    else
      call binary(1)
      if (x_type /= t_number .and. x_type /= t_bool) call error('a single value expected')
      call to_value(x_type)
      call new_copy(its_place)
      call new_local(name, its_place, x_type)
    end if
  end subroutine let_statement

  subroutine assignment()                        ! = += -= to the place in x
    integer :: operator, wanted, its_base, its_distance
    operator = mod(kind, 256) + 256
    wanted = x_type
    its_base = x_base
    its_distance = x_distance
    if (its_base == x_value .or. wanted > t_bool) call error('no variable on the left')
    if (its_base == 0) call out_line('push t0')
    if (is('=')) then
      call next_token()
      call expression(wanted)
    else
      call to_value(t_number)
      call out_line('push t0')
      call next_token()
      call expression(t_number)
      call out_line('copy t1 t0')
      call out_line('pop t0')
      call out_operator(operator)
    end if
    if (its_base == 0) call out_line('pop t1')
    if (its_base == 0) its_base = 1
    call memory('store64 t0 t', its_base, its_distance)
  end subroutine assignment

  recursive subroutine condition(label)          ! jumps if it is false
    integer, intent(in) :: label
    call expression(t_bool)
    call out_number('jump_is t0 0 l', label)
  end subroutine condition

  recursive subroutine if_statement()
    integer :: other, behind
    call new_label(other)
    call new_label(behind)
    call condition(other)
    call block()
    call out_number('jump l', behind)
    call out_number(':l', other)
    call take_word(w_else)
    if (taken) then
      call take_word(w_if)
      if (taken) then
        call if_statement()
      else
        call block()
      end if
    end if
    call out_number(':l', behind)
  end subroutine if_statement

  recursive subroutine loop(word)                ! while condition { }, or for name in low..high { }
    integer, intent(in) :: word
    integer :: old_break, old_continue, top, step, behind, name, counter, high, count
    count = locals
    old_break = break_label
    old_continue = continue_label
    call new_label(top)
    call new_label(behind)
    step = top
    if (word == w_while) then
      call out_number(':l', top)
      call condition(behind)
    else
      call new_label(step)
      call take_name(name)
      call expect_word(w_in)
      call expression(t_number)
      call new_copy(counter)
      call expect('..')
      call expression(t_number)
      call new_copy(high)
      call new_local(name, counter, t_number)
      call out_number(':l', top)
      call memory('load64 t0 t', 7, counter)
      call memory('load64 t1 t', 7, high)
      call out_number('jump_less_equal t1 t0 l', behind)
    end if
    break_label = behind
    continue_label = step
    call block()
    if (step /= top) then
      call out_number(':l', step)
      call memory('load64 t0 t', 7, counter)
      call out_line('add_number t0 1')
      call memory('store64 t0 t', 7, counter)
    end if
    call out_number('jump l', top)
    call out_number(':l', behind)
    break_label = old_break
    continue_label = old_continue
    call leave_scope(count)
  end subroutine loop

  recursive subroutine match_statement()         ! match number { A | B => statement, _ => statement }
    integer :: copy, n, body, next, behind
    logical :: more
    call expression(t_number)
    call new_copy(copy)
    call new_label(behind)
    call expect('{')
    call take_word(w_otherwise)
    do while (.not. taken)
      call new_label(body)
      call new_label(next)
      call memory('load64 t0 t', 7, copy)
      more = .true.
      do while (more)
        call constant(n)
        call out('jump_is t0 ')
        call out_hex(n)
        call out_number(' l', body)
        call take('|')
        more = taken
      end do
      call out_number('jump l', next)
      call out_number(':l', body)
      call match_arm()
      call out_number('jump l', behind)
      call out_number(':l', next)
      call take_word(w_otherwise)
    end do
    call match_arm()
    call expect('}')
    call out_number(':l', behind)
  end subroutine match_statement

  recursive subroutine match_arm()
    call expect('=>')
    call statement()
    call take(',')
  end subroutine match_arm

  recursive subroutine simple_statement()        ! a call, an assignment, or the value of the function without return
    call binary(1)
    if (is('=') .or. is('+=') .or. is('-=')) then
      call assignment()
    else if (x_type /= t_none .and. .not. is(';')) then
      call to_value(result_type)                 ! stays in t0 up to the end of the function
    end if
  end subroutine simple_statement

  recursive subroutine statement()
    integer :: word
    word = 0
    if (kind == k_name .and. value <= w_return) word = value
    if (word /= 0) call next_token()
    if (is('{') .and. word == 0) then
      call block()
    else if (word == w_if) then
      call if_statement()
    else if (word == w_while .or. word == w_for) then
      call loop(word)
    else if (word == w_match) then
      call match_statement()
    else
      if (word == w_let) then
        call let_statement()
      else if (word == w_break .or. word == w_continue) then
        if (break_label == 0) call error('no loop')
        if (word == w_break) call out_number('jump l', break_label)
        if (word == w_continue) call out_number('jump l', continue_label)
      else if (word == w_return) then
        if (result_type /= t_none) call expression(result_type)
        call out_leave()
      else if (word /= 0) then
        call error('statement expected')
      else
        call simple_statement()
      end if
      if (.not. is(';') .and. .not. is(',') .and. .not. is('}')) call error('end of the statement expected')
    end if
  end subroutine statement

  recursive subroutine block()
    integer :: count
    count = locals
    call expect('{')
    call take('}')
    do while (.not. taken)
      call statement()
      call take(';')
      call take('}')
    end do
    call leave_scope(count)
  end subroutine block

  ! ====== Declarations ======

  subroutine expect_word(word)
    integer, intent(in) :: word
    call take_word(word)
    if (.not. taken) call error('another word expected')
  end subroutine expect_word

  subroutine take_type(t)                        ! of a single value
    integer, intent(out) :: t
    if (kind /= k_name .or. value < w_usize .or. value > w_bool) call error('type expected')
    t = t_number
    if (value == w_bool) t = t_bool
    call next_token()
  end subroutine take_type

  subroutine take_argument_type(t)               ! also &[u8], &Struct and &mut Struct
    integer, intent(out) :: t
    call take('&')
    if (.not. taken) then
      call take_type(t)
      return
    end if
    call take('[')
    if (taken) then
      call expect_word(w_u8)
      call expect(']')
      t = t_text
    else
      call take_word(w_mut)
      if (struct_name == 0) call error('unknown type')
      call expect_word(struct_name)
      t = t_struct
    end if
  end subroutine take_argument_type

  subroutine new_global(name, its_class, its_place)
    integer, intent(in) :: name, its_class, its_place
    if (class(name) /= 0) call error('name used twice')
    class(name) = its_class
    place(name) = its_place
  end subroutine new_global

  subroutine constant(n)
    integer, intent(out) :: n
    n = value
    if (kind == k_name) then
      if (class(value) /= c_constant) call error('constant expected')
      n = place(value)
    else if (kind /= k_number) then
      call error('constant expected')
    end if
    call next_token()
  end subroutine constant

  subroutine constant_declaration()              ! const NAME: usize = 5;
    integer :: name, t, n
    call take_name(name)
    call expect(':')
    call take_type(t)
    call expect('=')
    call constant(n)
    call new_global(name, c_constant, n)
    call expect(';')
  end subroutine constant_declaration

  subroutine struct_declaration()                ! struct Name { a: usize, b: [u8; SIZE] }
    integer :: name, t, elements
    if (struct_name /= 0) call error('only one struct')
    call take_name(struct_name)
    call expect('{')
    call take('}')
    do while (.not. taken)
      call take_name(name)
      call expect(':')
      elements = 0
      call take('[')
      if (taken) then
        call take_type(t)
        call expect(';')
        call constant(elements)
        call expect(']')
        if (elements < 1 .or. elements > 50000000) call error('unknown length')
      else
        call take_type(t)
      end if
      if (field_type(name) /= t_none) call error('name used twice')
      field_type(name) = t
      field_size(name) = elements
      field_place(name) = globals
      fields = fields + 1
      globals = globals + 8
      if (elements > 0) globals = globals + 8*(elements - 1)
      if (globals > 1000000000) call error('too many bytes of variables')
      if (.not. is('}')) call expect(',')
      call take('}')
    end do
  end subroutine struct_declaration

  subroutine new_function(name, signature, its_result)
    integer, intent(in) :: name, signature, its_result
    call new_global(name, c_function, 0)
    signature_of(name) = signature
    type(name) = its_result
  end subroutine new_function

  subroutine head(signature, its_result)         ! (n: usize, s: &[u8]) -> usize. The arguments become local names
    integer, intent(out) :: signature, its_result
    integer :: name, t, i, bytes
    signature = 1
    call expect('(')
    call take(')')
    do while (.not. taken)
      if (signature > 400000000) call error('too many arguments')
      call take_word(w_mut)
      call take_name(name)
      call expect(':')
      call take_argument_type(t)
      signature = 5*signature + t
      bytes = 8
      if (t == t_text) bytes = 16
      if (t == t_struct) bytes = 0
      do i = 1, locals                           ! the arguments before this one stand higher
        local_place(local_name(i)) = local_place(local_name(i)) + bytes
      end do
      call new_local(name, 8 + bytes, t)
      if (.not. is(')')) call expect(',')
      call take(')')
    end do
    its_result = t_none
    call take('->')
    if (taken) call take_type(its_result)
  end subroutine head

  subroutine function_head()                     ! and the way to the end of its body
    integer :: name, signature, its_result, start, depth
    call take_name(name)
    start = token
    call new_function(name, 0, t_none)
    place(name) = start
    call head(signature, its_result)
    signature_of(name) = signature
    type(name) = its_result
    call leave_scope(0)
    call expect('{')
    depth = 1
    do while (depth > 0)
      if (is('{')) depth = depth + 1
      if (is('}')) depth = depth - 1
      if (kind == k_end) call error('} expected')
      call next_token()
    end do
  end subroutine function_head

  subroutine function_body(name)                 ! the space of its variables is known at its end only
    integer, intent(in) :: name
    integer :: signature, label
    call go_to(place(name))
    call head(signature, result_type)
    frame = 0
    break_label = 0
    call new_label(label)
    call out_number(':l', label)
    call block()
    call out_leave()
    call leave_scope(0)
    call out_name(':f_', name)
    call out_line('push t7')
    call out_line('stack_to t7')
    call out_number('reserve ', frame)
    call out_number('jump l', label)
  end subroutine function_body

  subroutine declaration()
    integer :: word
    word = 0
    if (kind == k_name) word = value
    call next_token()
    if (word == w_mod .or. word == w_use) then   ! mod host; use host::*;
      do while (.not. is(';'))
        if (kind == k_end) call error('; expected')
        call next_token()
      end do
      call next_token()
    else if (word == w_const) then
      call constant_declaration()
    else if (word == w_struct) then
      call struct_declaration()
    else if (word == w_fn) then
      call function_head()
    else
      call error('declaration expected')
    end if
  end subroutine declaration

end program r1
