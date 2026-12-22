module housewife;


void main(CVillager* self)
{
  long lBefore = 0;
  long hHovel = self->m_hWorkingSpot;

  TSLPoint ptEntry;

  //pHousewife->GetGPos(&ptEntry);
  //hHovel = ROH(FindNearestRealObj(&ptEntry, 100, "CHovel", 0));

  while (1)
  {
    //if (InDangerZone(self))
    //  v_idle::HideFromDanger(self, &lBefore);
    //else
    {
      rnd_switch
      {
      prob 5: // Sweep around the yard of the hovel:
        {
          long i;

          for (i = 0; i < 3; i++)
          {
            TSL3DPoint ptSweep;
            CMapObj* pHovel = HMO(hHovel);

            pHovel->GetRandomRefPoint("sweep", &ptSweep);
            if (MSR_ARRIVED == unit::WalkToPt(self, &ptSweep, 0, &lBefore))
              self->Animate("sweep");
          }
        }
      prob 5: loafer::VisitNeighbour(self);
      prob 5: loafer::GoShopping(self);
      prob 10: loafer::Converse(self);
      default: villager::GoInBuilding(self, hHovel, GetRangedRnd(15000, 20000));
      }
    }
    yield;
  }
};