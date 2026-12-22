module a_rebel_joining;

int main(long hRebel, long hLeader)
{
  long  res = 0;
  long  h;
  CArmy *pArmy, *pLeader;
  
  TrackRebelScripts(1);
  
  pArmy = HMO(hRebel);
  if (!pArmy) {
    TrackRebelScripts(-1);
    return 0;
  }
  
  pArmy->SetStatusID(AS_MARCHING);
  
  while (res < MSR_ARRIVED){
    res = pArmy->MoveTowardsH(this, hLeader, 50, 500, (long *) 0);
    pArmy = HMO(hRebel);
    pLeader = HMO(hLeader);
    if (!pArmy || !pLeader || !IsRebel(pLeader)) {
      TrackRebelScripts(-1);
      DestroyMapObj(pArmy);
      return 0;
    }
  }
  
  TrackRebelScripts(-1);
  JoinRebel(pArmy);
  return 0;
};
