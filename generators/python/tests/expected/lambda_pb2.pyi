import importlib
_all_pb2 = importlib.import_module('shop.import.all_pb2')
from shop import types_v1_pb2 as _types_v1_pb2
from google.protobuf import descriptor as _descriptor
from google.protobuf import message as _message
from collections.abc import Mapping as _Mapping
from typing import Any as _Any, ClassVar as _ClassVar, Optional as _Optional, Union as _Union

DESCRIPTOR: _descriptor.FileDescriptor
GLOBAL_FIELD_NUMBER: int
global: _descriptor.FieldDescriptor

class None(_message.Message):
    __slots__ = ("inner",)
    class pass(_message.Message):
        __slots__ = ("number",)
        NUMBER_FIELD_NUMBER: _ClassVar[int]
        number: int
        def __init__(self, number: _Optional[int] = ...) -> None: ...
    INNER_FIELD_NUMBER: _ClassVar[int]
    IS_FIELD_NUMBER: _ClassVar[int]
    inner: getattr(globals()['None'], 'pass')
    def __init__(self, inner: _Optional[_Union[getattr(globals()['None'], 'pass'), _Mapping[_Any, _Any]]] = ..., **kwargs) -> None: ...

class Later(_message.Message):
    __slots__ = ("first", "second")
    FIRST_FIELD_NUMBER: _ClassVar[int]
    SECOND_FIELD_NUMBER: _ClassVar[int]
    first: globals()['None']
    second: getattr(globals()['None'], 'pass')
    def __init__(self, first: _Optional[_Union[globals()['None'], _Mapping[_Any, _Any]]] = ..., second: _Optional[_Union[getattr(globals()['None'], 'pass'), _Mapping[_Any, _Any]]] = ...) -> None: ...
