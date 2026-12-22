module shepherd;



void main(CVillager* self)
{
  long hSheepFarm = self->m_hWorkingSpot;
  
  while (1)
  {
    TSL3DPoint ptPasture;

    FindPasturePlace(self, 500, 20, &ptPasture);
    unit::WalkToPt(self, &ptPasture, 0, (long*)0);
    self->Animate("pasture");
    yield;
  }
};
