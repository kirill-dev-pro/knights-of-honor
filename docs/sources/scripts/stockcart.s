module StockCart;



void main(CStockCart* self, long hStockpile, word wCargo, byte bSurplus)
{
  TSLPoint ptEdgePos;
  CStockpile* pStockpile;

  // Remember where we entered the map from and go to the stockpile:
  self->GetPos(&ptEdgePos);
  unit::MoveToHandle(self, hStockpile, 0);
  
  // Fill or empty the stockpile accordingly:
  if (pStockpile = (CStockpile*)(HMO(hStockpile)))
  {
    pStockpile->DetachCart();

    if (bSurplus)
    {
      pStockpile->Empty();
      self->SetCargo(wCargo);
    }
    else
    {
      pStockpile->Fill();
      self->SetCargo(VC_NONE);
    }
  }

  // Go back out of the map:
  unit::MoveToXY(self, ptEdgePos.x, ptEdgePos.y, 0);
  //self->Die();
  DestroyMapObj(self);
};