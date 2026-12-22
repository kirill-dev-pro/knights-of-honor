module farmer;



void main(CVillager* self, long* plBefore)
{
  long hField = self->m_hWorkingSpot;

  while (1)
  {
    TSL3DPoint ptWork;

    GetFieldWorkPos(hField, &ptWork);
    unit::WalkToPt(self, &ptWork, 0, (long*)0);

    switch (GetFieldLevel(hField) + 2)
    {
    case  0: self->Animate("turn");
    case  1: self->Animate("sow");
    case  2: self->Animate("till");
    case  3: self->Animate("till");
    case  4: self->Animate("till");
    case  5: self->Animate("till");
    case  6: self->Animate("till");
    case  7:
      {
        long hPile;

        self->Animate("reap");
        self->m_wCarry = VC_SHEAF;
        hPile = GetBestStockpileH(hField, 500, VC_SHEAF, FALSE);
        villager::Unload(self, hPile, 0);
      }
    }

    yield;
  }
};