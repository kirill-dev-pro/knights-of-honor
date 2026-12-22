module pig_tender;


void main(CVillager* self)
{
  long hPigFarm = self->m_hWorkingSpot;
  CPigFarm* pPigFarm;
  TSL3DPoint ptPigFarm;
  TSL3DPoint ptWanderTarget; // TODO: This is temporary

  (HMO(hPigFarm))->GetPos(&ptPigFarm);

  while (1)
  {
    TSLPoint ptFeed;
    villager::GetOutdoors(self);
    (HMO(hPigFarm))->GetRandomRefPoint("feed", &ptFeed);
    unit::WalkToPt(self, &ptFeed, 0, (long*)0);
    
    (HMO(hPigFarm))->GetRandomRefPoint("feed_face", &ptFeed);
    self->FaceTo(&ptFeed);

    pPigFarm = (CPigFarm*)HMO(hPigFarm);
    pPigFarm->GatherPigs(&ptFeed);
    
    self->Animate("feed_pigs");

    pPigFarm = (CPigFarm*)HMO(hPigFarm);
    pPigFarm->ScatterPigs();

    GetVillagerWanderTarget(self, 600, &ptWanderTarget);
    unit::WalkToPt(self, &ptWanderTarget, 0, (long*)0);
    
    yield;
  }
};