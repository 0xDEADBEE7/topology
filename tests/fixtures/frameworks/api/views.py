from typing import TYPE_CHECKING

from fastapi import APIRouter

if TYPE_CHECKING:
    from .schema import Item

router = APIRouter()


@router.get("/items/{item_id}", response_model=None)
async def item(item_id: str) -> "Item":
    """Return one item."""
    return {"id": item_id}
