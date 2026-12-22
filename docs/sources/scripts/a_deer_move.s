module a_deer_move;

void main(long hU, long dstX, long dstY)
{
  CUnit       *pU;
  long        res;
  TSL3DPoint  pt;

  while (777) {
    long res;
    pU = HMO(hU);
    if (!pU)
      return;

    //Get noise point      
    if (!GetWVAnimalPt(pU, &pt)) 
      break;
    
    //Move toward!
    res = unit::MoveToPt(pU, &pt, 0);
    if (res == MSR_NOPATH)
      break;
      
    pU = HMO(hU);
    if (!pU)
      return;

    this->Sleep(GetRangedRnd(1000, 5000));
  }

  pU = HMO(hU);
  if (!pU)
    return;
  
  //Dissappear!
  DestroyMapObj(pU);
};