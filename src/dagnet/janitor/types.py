from enum import StrEnum


class Action(StrEnum):
    ARCHIVE = "archive"
    DELETE_ARCHIVED = "delete_archived"
    DELETE_TRANSIENT = "delete_transient"
    DELETE_ORPHAN = "delete_orphan"
    FINISH_DELETE = "finish_delete"
