module citizen;



void main(CVillager* self)
{
  //long hHome = self->m_hWorkingSpot;
  long lPrevious = 0;
  TSLPoint ptWanderTarget;

  this->Sleep(GetRangedRnd(1, 5000));

  while (1)
  {
    long lResult = loafer::Loiter(self, lPrevious);
    if (lResult)
      lPrevious = lResult;
    else
      this->Sleep(1000);
  }

  //while (1)
  //{
  //  loafer::Loiter();
  //  GetVillagerWanderTarget(self, 600, &ptWanderTarget);
  //  unit::MoveToXY(self, ptWanderTarget.x, ptWanderTarget.y, 0);
  //  self->Animate("idle");
  //}
};