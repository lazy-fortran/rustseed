! R1: translates to A2 the part of Rust in which r2.rs is written. Written in the Fortran of F0, on top of first_stage.f90 and
! small_language.f90.
!
! In this Rust there are usize, i64, u8 and bool, constants, functions with single values as results, let, if, while, for over a
! range, match with numbers, break, continue, return, = += -= and all operators but | and ^. The value of a function can stand at
! its end without return. There is one struct, whose fields are single values and arrays, and one variable of it, in main. All
! other functions get it as a reference, so its fields are the global variables of the program and nothing has to be passed.
! A text b"..." is an argument of type &[u8]. A name inside a function has one meaning at a time. Everything else is rejected.
!
! Numbers have 64 bits and no type of their own here. That usize, i64 and u8 agree, and the rules for references, are left to rustc,
! which translates the same source as a test. Every index, every division and every shift is checked while the program runs.
program r1
  use first_stage
  use small_language
  implicit none

  ! The words of the language, then the names that mean something, in the order of enter_words
  integer, parameter :: w_mod = 1, w_use = 2, w_const = 3, w_struct = 4, w_fn = 5, w_let = 6, w_if = 7, w_while = 8, w_for = 9
  integer, parameter :: w_match = 10, w_break = 11, w_continue = 12, w_return = 13, w_else = 14, w_mut = 15, w_in = 16, w_as = 17
  integer, parameter :: w_true = 18, w_false = 19, w_otherwise = 20, w_usize = 21, w_i64 = 22, w_u8 = 23, w_bool = 24
  integer, parameter :: w_len = 26, w_get_byte = 27

  ! As a field of the struct
  integer :: struct_name, fields                 ! 0 as long as there is none
  integer :: field_type(name_limit)              ! t_none: no field
  integer :: field_place(name_limit)             ! distance from t6
  integer :: field_size(name_limit)              ! elements of an array, 0 for a single value
  logical :: has_variable

  integer :: i
  integer :: break_label, continue_label         ! 0 outside of loops

  call begin()
  call enter_words('mod use const struct fn let if while for match break continue return else mut in as true false _ ')
  call enter_words('usize i64 u8 bool b len get_byte put_byte put_error_byte stop ')
  call read_tokens()
  do i = 1, names
    field_type(i) = t_none
  end do
  struct_name = 0
  fields = 0
  has_variable = .false.
  call begin_program(w_bool, t_truth)
  call host_functions(w_get_byte)
  do while (kind /= k_end)
    call declaration()
  end do
  do i = 1, names                                ! now all functions are known
    if (class(i) == c_function .and. place(i) /= 0) call function_body(i)
  end do
  call out_end(globals)

contains

  ! ====== Tokens ======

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
        call read_text(.false.)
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

  ! ====== Expressions ======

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
      call element(field_type(name), field_place(name), field_size(name))
    end if
  end subroutine field

  recursive subroutine text(name)                ! the text itself, .len() or one byte of it
    integer, intent(in) :: name
    if (is('[')) then
      call index_expression()
      call argument_element(name, 0)
      call out_line('load8 t0 t0 0')
      call set_value(t_number)
      return
    end if
    call variable(name)
    call take('.')
    if (taken) then
      call expect_word(w_len)
      call expect('(')
      call expect(')')
      call out_line('copy t0 t1')
      call set_value(t_number)
    end if
  end subroutine text

  recursive subroutine arguments(name)           ! of a call
    integer, intent(in) :: name
    integer :: signature, pushed
    signature = 1
    pushed = 0
    call expect('(')
    call take(')')
    do while (.not. taken)
      call binary(1)
      call push_argument()
      signature = signature_with(signature, x_type)
      pushed = pushed + bytes(x_type)
      call take_end(')')
    end do
    call end_call(name, signature, pushed)
  end subroutine arguments

  recursive subroutine named(name)
    integer, intent(in) :: name
    if (is('(')) then
      call arguments(name)
    else if (local_place(name) /= 0 .and. local_type(name) == t_array) then
      call text(name)
    else
      call variable(name)
      if (x_type == t_struct .and. is('.')) call field()
    end if
  end subroutine named

  recursive subroutine primary()
    integer :: name
    if (kind == k_number) then
      call set_number(value)
      call next_token()
    else if (kind == k_text) then
      call out_text(value, '')
      call set_value(t_array)
      call next_token()
    else if (is_word(w_true) .or. is_word(w_false)) then
      call out_number('set t0 ', w_false - value)
      call set_value(t_truth)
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
      call invert()
    else if (is('-')) then
      call next_token()
      call unary()
      call negate()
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
      call left_side(present, label)
      call binary(present + 1)
      call right_side(present, label, operator)
      present = level()
    end do
  end subroutine binary

  ! ====== Statements ======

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
      call take_end('}')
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
      if (x_type /= t_number .and. x_type /= t_truth) call error('a single value expected')
      call to_value(x_type)
      call new_copy(its_place)
      call new_local(name, its_place, x_type)
    end if
  end subroutine let_statement

  recursive subroutine assignment()              ! = += -= to the place in x
    integer :: operator, wanted, base, distance, label
    operator = mod(kind, 256) + 256
    wanted = x_type
    base = x_base
    distance = x_distance
    if (wanted > t_truth) call error('no single value on the left')
    call push_place()
    if (is('=')) then
      call next_token()
      call expression(wanted)
    else
      call left_side(3, label)
      call expression(t_number)
      call right_side(3, label, operator)
    end if
    call store(base, distance)
  end subroutine assignment

  recursive subroutine condition(label)          ! jumps if it is false
    integer, intent(in) :: label
    call expression(t_truth)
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
      call out_memory('load64 t0 t', 7, counter)
      call out_memory('load64 t1 t', 7, high)
      call out_number('jump_less_equal t1 t0 l', behind)
    end if
    break_label = behind
    continue_label = step
    call block()
    if (step /= top) then
      call out_number(':l', step)
      call out_memory('load64 t0 t', 7, counter)
      call out_line('add_number t0 1')
      call out_memory('store64 t0 t', 7, counter)
    end if
    call out_number('jump l', top)
    call out_number(':l', behind)
    break_label = old_break
    continue_label = old_continue
    call leave_scope(count)
  end subroutine loop

  recursive subroutine match_statement()         ! match number { A | B => statement, _ => statement }
    integer :: n, body, next, behind
    logical :: more
    call expression(t_number)                    ! stays in t0 up to the arm that fits
    call new_label(behind)
    call expect('{')
    call take_word(w_otherwise)
    do while (.not. taken)
      call new_label(body)
      call new_label(next)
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

  subroutine take_type(t)                        ! of a single value
    integer, intent(out) :: t
    if (kind /= k_name .or. value < w_usize .or. value > w_bool) call error('type expected')
    t = t_number
    if (value == w_bool) t = t_truth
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
      t = t_array
    else
      call take_word(w_mut)
      call expect_word(struct_name)
      t = t_struct
    end if
  end subroutine take_argument_type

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
        if (elements == 0) call error('unknown length')
      else
        call take_type(t)
      end if
      if (field_type(name) /= t_none) call error('name used twice')
      field_type(name) = t
      field_size(name) = elements
      call new_space(elements, field_place(name))
      fields = fields + 1
      call take_end('}')
    end do
  end subroutine struct_declaration

  subroutine head(signature, its_result)         ! (n: usize, s: &[u8]) -> usize
    integer, intent(out) :: signature, its_result
    integer :: name, t
    signature = 1
    call expect('(')
    call take(')')
    do while (.not. taken)
      call take_word(w_mut)
      call take_name(name)
      call expect(':')
      call take_argument_type(t)
      call new_argument(name, t)
      signature = signature_with(signature, t)
      call take_end(')')
    end do
    its_result = t_none
    call take('->')
    if (taken) call take_type(its_result)
  end subroutine head

  subroutine function_head()
    integer :: name, signature, its_result
    call take_name(name)
    call new_global(name, c_function, token)
    call head(signature, its_result)
    call end_head(name, signature, its_result)
  end subroutine function_head

  subroutine function_body(name)
    integer, intent(in) :: name
    integer :: signature, label
    call go_to(place(name))
    call head(signature, result_type)
    break_label = 0
    call begin_body(label)
    call block()
    call end_body(name, label)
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
